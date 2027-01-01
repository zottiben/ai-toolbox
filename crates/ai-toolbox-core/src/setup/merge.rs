//! Three-way merge of a setting: what the machine has, what the setup ships, and what the
//! setup last installed.
//!
//! Value by value rather than key by key, because one setting can hold many independent
//! ones. Somebody who adds a model to `compaction.modelOverrides` has not taken over the
//! whole of `compaction`.

use serde_json::{Map, Value};

#[derive(Debug, Default, Clone, PartialEq)]
pub(super) struct Merged {
    /// What the setting should hold, or `None` to leave it out.
    pub value: Option<Value>,
    /// The part of it that the setup installed.
    pub record: Option<Value>,
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    /// Installed before, and since removed here by hand.
    pub dropped: usize,
    /// Path, what is here, what the setup ships.
    pub conflicts: Vec<(String, Value, Value)>,
}

impl Merged {
    fn tally(&mut self, other: &Merged) {
        self.added += other.added;
        self.updated += other.updated;
        self.removed += other.removed;
        self.dropped += other.dropped;
        self.conflicts.extend(other.conflicts.iter().cloned());
    }
}

/// `take` settles a conflict, or a removal made by hand, in favour of the setup.
pub(super) fn merge(
    path: &str,
    current: Option<&Value>,
    shipped: Option<&Value>,
    installed: Option<&Value>,
    take: bool,
) -> Merged {
    match (current, shipped, installed) {
        (None | Some(Value::Object(_)), Some(Value::Object(ship)), _) => {
            object(path, current, Some(ship), installed, take)
        }
        (Some(Value::Object(_)), None, Some(Value::Object(_))) => {
            object(path, current, None, installed, take)
        }
        (None | Some(Value::Array(_)), Some(Value::Array(ship)), _) => {
            array(current, ship, installed, take)
        }
        (Some(Value::Array(_)), None, Some(Value::Array(_))) => {
            array(current, &[], installed, take)
        }
        _ => scalar(path, current, shipped, installed, take),
    }
}

fn object(
    path: &str,
    current: Option<&Value>,
    shipped: Option<&Map<String, Value>>,
    installed: Option<&Value>,
    take: bool,
) -> Merged {
    let empty = Map::new();
    let have = current.and_then(Value::as_object).unwrap_or(&empty);
    let ship = shipped.unwrap_or(&empty);
    let was = installed.and_then(Value::as_object).unwrap_or(&empty);

    let mut out = Merged::default();
    let mut value = have.clone();
    let mut record = Map::new();
    for key in ship
        .keys()
        .chain(was.keys().filter(|k| !ship.contains_key(*k)))
    {
        let inner = merge(
            &format!("{path}.{key}"),
            have.get(key),
            ship.get(key),
            was.get(key),
            take,
        );
        out.tally(&inner);
        match inner.value {
            Some(inner) => {
                value.insert(key.clone(), inner);
            }
            None => {
                value.shift_remove(key);
            }
        }
        if let Some(inner) = inner.record {
            record.insert(key.clone(), inner);
        }
    }
    let keep = !value.is_empty() || (current.is_some() && out.removed == 0);
    out.value = keep.then_some(Value::Object(value));
    out.record = (!record.is_empty()).then_some(Value::Object(record));
    out
}

fn array(
    current: Option<&Value>,
    shipped: &[Value],
    installed: Option<&Value>,
    take: bool,
) -> Merged {
    let have = current.and_then(Value::as_array).map_or(&[][..], |a| a);
    let was = installed.and_then(Value::as_array).map_or(&[][..], |a| a);

    let mut out = Merged::default();
    let mut value = have.to_vec();
    let mut record = Vec::new();
    for member in shipped {
        if have.contains(member) {
            record.push(member.clone());
        } else if was.contains(member) && !take {
            out.dropped += 1;
            record.push(member.clone());
        } else {
            out.added += 1;
            value.push(member.clone());
            record.push(member.clone());
        }
    }
    for member in was {
        if !shipped.contains(member) && have.contains(member) {
            out.removed += 1;
            value.retain(|v| v != member);
        }
    }
    let keep = !value.is_empty() || (current.is_some() && out.removed == 0);
    out.value = keep.then_some(Value::Array(value));
    out.record = (!record.is_empty()).then_some(Value::Array(record));
    out
}

fn scalar(
    path: &str,
    current: Option<&Value>,
    shipped: Option<&Value>,
    installed: Option<&Value>,
    take: bool,
) -> Merged {
    let mut out = Merged {
        value: current.cloned(),
        ..Merged::default()
    };
    match (current, shipped) {
        (_, None) => {
            if current.is_some() && current == installed {
                out.removed = 1;
                out.value = None;
            }
        }
        (None, Some(_)) if installed.is_some() && !take => {
            out.dropped = 1;
            out.record = installed.cloned();
        }
        (None, Some(ship)) => {
            out.added = 1;
            out.value = Some(ship.clone());
            out.record = Some(ship.clone());
        }
        (Some(have), Some(ship)) if have == ship => out.record = Some(ship.clone()),
        (Some(have), Some(ship)) if take || installed == Some(have) => {
            out.updated = 1;
            out.value = Some(ship.clone());
            out.record = Some(ship.clone());
        }
        (Some(have), Some(ship)) => {
            out.conflicts
                .push((path.to_string(), have.clone(), ship.clone()));
            out.record = installed.cloned();
        }
    }
    out
}

/// Layer one profile's settings over another's. Later profiles win a value, and lists
/// gain members.
pub(super) fn overlay(onto: &mut Value, from: &Value) {
    match (onto, from) {
        (Value::Object(onto), Value::Object(from)) => {
            for (key, value) in from {
                match onto.get_mut(key) {
                    Some(existing) => overlay(existing, value),
                    None => {
                        onto.insert(key.clone(), value.clone());
                    }
                }
            }
        }
        (Value::Array(onto), Value::Array(from)) => {
            for value in from {
                if !onto.contains(value) {
                    onto.push(value.clone());
                }
            }
        }
        (onto, from) => *onto = from.clone(),
    }
}
