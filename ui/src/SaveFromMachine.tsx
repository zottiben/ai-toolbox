import { useState } from "react";
import { api } from "./api";
import { pluralise, tilde } from "./format";
import { useLoad } from "./hooks";
import type { MachineSetup, SetupKind, SetupSaved } from "./types";

const KINDS: Record<SetupKind, string> = {
  setting: "Pi setting",
  package: "Pi package",
  extension: "Pi extension",
  adapter: "MCP adapter setting",
  mcp: "MCP server",
  instructions: "instructions",
  skill: "skill",
};

interface Props {
  profiles: MachineSetup["profiles"];
  onSaved: () => void;
}

/** The value of the choice that asks for a name. No profile can be called this. */
const NEW = "";

/** From here into the catalogue, which is how the other machines get it. */
export function SaveFromMachine({ profiles, onSaved }: Props) {
  const local = useLoad(() => api.setupLocal(), []);
  const [picked, setPicked] = useState<string[]>([]);
  const [profile, setProfile] = useState("base");
  const [newName, setNewName] = useState("");
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState<SetupSaved | null>(null);
  const [error, setError] = useState<string | null>(null);

  const items = local.data ?? [];
  const additions = items.some((item) => picked.includes(item.id) && !item.replaces);
  // Only additions need a profile. A change goes back to the one that has it.
  const target = !additions ? "base" : profile === NEW ? newName.trim() : profile;

  async function save() {
    setSaving(true);
    setError(null);
    try {
      setSaved(await api.setupSave(picked, target));
      setPicked([]);
      if (additions) setProfile(target);
      setNewName("");
      local.reload();
      onSaved();
    } catch (err) {
      setError((err as Error).message);
    } finally {
      setSaving(false);
    }
  }

  return (
    <section className="panel" aria-label="Save from this machine">
      <div className="panel-head">
        <h2>Save from this machine</h2>
      </div>
      <p className="muted small">
        What you have here and the catalogue does not. Your other machines get it from there, and so
        does anyone else who can read the catalogue, so nothing is picked for you.
      </p>
      {(error ?? local.error) && (
        <p className="bad" role="alert">
          {error ?? local.error}
        </p>
      )}
      {saved && (
        <div className="note" role="status">
          <p>
            Saved {pluralise(saved.files.length, "file")} in {tilde(saved.root)}. Read what changed
            there, then commit and push.
          </p>
          <pre className="output">{saved.files.join("\n")}</pre>
        </div>
      )}
      {local.loading && !local.data && <p className="muted">Comparing…</p>}
      {local.data && items.length === 0 && (
        <p className="ok">The catalogue has everything this machine does.</p>
      )}

      {items.map((item) => (
        <label className="save-row" key={item.id}>
          <input
            type="checkbox"
            checked={picked.includes(item.id)}
            disabled={saving || item.blocked !== null}
            onChange={(event) =>
              setPicked(
                event.target.checked
                  ? [...picked, item.id]
                  : picked.filter((id) => id !== item.id),
              )
            }
          />
          <span>
            <strong>{item.name}</strong>{" "}
            <span className="muted small">
              {KINDS[item.kind]}
              {item.replaces && ` · changes ${item.replaces}`}
            </span>
          </span>
          {item.blocked ? (
            <span className="more warn">Cannot be saved: {item.blocked}</span>
          ) : (
            <span className="more muted">{item.detail}</span>
          )}
        </label>
      ))}

      {items.length > 0 && (
        <footer className="step-foot">
          <span className="save-to small">
            <label>
              New items go in{" "}
              <select
                value={profile}
                disabled={saving || !additions}
                onChange={(event) => setProfile(event.target.value)}
              >
                {profiles.map(({ name, label }) => (
                  <option key={name} value={name}>
                    {label || name}
                  </option>
                ))}
                <option value={NEW}>New profile…</option>
              </select>
            </label>
            {profile === NEW && additions && (
              <input
                type="text"
                aria-label="Name of the new profile"
                placeholder="home-lab"
                value={newName}
                disabled={saving}
                onChange={(event) => setNewName(event.target.value)}
              />
            )}
          </span>
          <button
            className="primary"
            disabled={saving || picked.length === 0 || target === ""}
            onClick={save}
          >
            {saving ? "Saving…" : `Save ${pluralise(picked.length, "item")}`}
          </button>
        </footer>
      )}
    </section>
  );
}
