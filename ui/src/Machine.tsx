import { useEffect, useRef, useState } from "react";
import { api } from "./api";
import { pluralise, tilde } from "./format";
import { SaveFromMachine } from "./SaveFromMachine";
import type {
  MachineSetup,
  SetupApplied,
  SetupChoices,
  SetupItem,
  SetupKind,
} from "./types";

const STEPS: { title: string; kinds: SetupKind[]; about: string }[] = [
  {
    title: "Profiles",
    kinds: [],
    about: "Every machine gets the base. Add a profile for what only this kind of machine needs.",
  },
  {
    title: "Settings and packages",
    kinds: ["setting", "package", "extension"],
    about: "Pi's own settings, and the packages it loads. A value you changed here stays yours.",
  },
  {
    title: "MCP servers",
    kinds: ["adapter", "mcp"],
    about: "Servers Pi has in every session. A repo's own servers are set up in that project.",
  },
  {
    title: "Instructions and skills",
    kinds: ["instructions", "skill"],
    about: "What Pi reads before any project. Your own text around these blocks is not touched.",
  },
  {
    title: "Review",
    kinds: [],
    about: "Exactly what will change. Anything replaced or removed is backed up first.",
  },
];
const REVIEW = STEPS.length - 1;

export function machineLabel(setup: MachineSetup): string {
  if (setup.first_run) return "not set up";
  return setup.changes.length === 0
    ? "up to date"
    : pluralise(setup.changes.length, "change");
}

export function machineTone(setup: MachineSetup): string {
  if (setup.first_run) return "muted";
  return setup.changes.length === 0 ? "ok" : "warn";
}

/** Apply an item's other option to what has been chosen so far. */
export function toggled(choices: SetupChoices, item: SetupItem): SetupChoices {
  if (!item.toggle) return choices;
  const put = (list: string[], wanted: boolean) => {
    const rest = list.filter((id) => id !== item.id);
    return wanted ? [...rest, item.id] : rest;
  };
  return {
    ...choices,
    decline: put(choices.decline, item.toggle.decline),
    accept: put(choices.accept, item.toggle.accept),
  };
}

function sameChoices(a: SetupChoices, b: SetupChoices | null): boolean {
  const key = (choices: SetupChoices) =>
    JSON.stringify([[...choices.profiles].sort(), [...choices.decline].sort()]);
  return b !== null && key(a) === key(b);
}

export function Machine({ onChanged }: { onChanged: () => void }) {
  const [tab, setTab] = useState<"setup" | "save">("setup");
  const [setup, setSetup] = useState<MachineSetup | null>(null);
  const [remembered, setRemembered] = useState<SetupChoices | null>(null);
  const [step, setStep] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [planning, setPlanning] = useState(false);
  const [applying, setApplying] = useState(false);
  const [applied, setApplied] = useState<{ result: SetupApplied; after: string[] } | null>(null);
  // Two quick clicks ask twice, and only the answer to the second is worth showing.
  const latest = useRef(0);

  async function show(load: () => Promise<MachineSetup>, otherwise = setup) {
    const mine = ++latest.current;
    setPlanning(true);
    setError(null);
    try {
      const next = await load();
      if (latest.current === mine) setSetup(next);
      return next;
    } catch (err) {
      if (latest.current === mine) {
        setError((err as Error).message);
        setSetup(otherwise);
      }
    } finally {
      if (latest.current === mine) setPlanning(false);
    }
  }

  async function reload() {
    const current = await show(() => api.setup());
    if (current) setRemembered(current.choices);
  }

  useEffect(() => {
    void reload();
    // Once, when the page opens. Later reloads follow an apply.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  function choose(choices: SetupChoices) {
    setApplied(null);
    // Shown as chosen straight away, so a click is never in doubt while it is planned.
    if (setup) setSetup({ ...setup, choices });
    void show(() => api.setupPlan(choices), setup);
  }

  async function apply(from: MachineSetup) {
    setApplying(true);
    setError(null);
    try {
      const result = await api.setupApply(from.id, from.choices);
      setApplied({ result, after: from.after });
      onChanged();
      await reload();
    } catch (err) {
      const message = (err as Error).message;
      // The usual reason is that a file moved, and then the changes on screen are old.
      await show(() => api.setupPlan(from.choices));
      setError(message);
    } finally {
      setApplying(false);
    }
  }

  const busy = planning || applying;
  const count = setup?.changes.length ?? 0;
  // A choice can change nothing on disk and still be worth keeping, and a machine that
  // already matches is not set up until it is remembered.
  const unsaved =
    setup !== null && (setup.first_run || !sameChoices(setup.choices, remembered));

  return (
    <main className="detail">
      <header className="detail-head">
        <div>
          <h1>This machine</h1>
          <p className="path">Pi settings, packages, MCP servers, instructions and skills</p>
        </div>
      </header>

      <nav className="tabs" aria-label="Direction">
        <button className={tab === "setup" ? "chip on" : "chip"} onClick={() => setTab("setup")}>
          Set up this machine
        </button>
        <button className={tab === "save" ? "chip on" : "chip"} onClick={() => setTab("save")}>
          Save from this machine
        </button>
      </nav>

      {tab === "save" ? (
        <SaveFromMachine
          profiles={setup?.profiles ?? []}
          onSaved={() => {
            onChanged();
            // Planned with what is chosen so far, which a save has nothing to do with.
            if (setup) void show(() => api.setupPlan(setup.choices));
          }}
        />
      ) : (
        <>
          {error && (
            <p className="bad" role="alert">
              {error}
            </p>
          )}
          {!setup && !error && <p className="muted">Reading this machine…</p>}
          {setup?.blocked && <p className="warn">{setup.blocked}</p>}

          {setup && (
            <>
              <ol className="steps">
                {STEPS.map(({ title }, at) => (
                  <li key={title}>
                    <button
                      aria-current={at === step ? "step" : undefined}
                      onClick={() => setStep(at)}
                      disabled={applying}
                    >
                      <span className="number">
                        {at + 1} of {STEPS.length}
                      </span>
                      <span>{title}</span>
                      {at === REVIEW && count > 0 && (
                        <span className="count">{pluralise(count, "change")}</span>
                      )}
                    </button>
                  </li>
                ))}
              </ol>

              <section className="panel" aria-label={STEPS[step]?.title} aria-busy={busy}>
                <div className="panel-head">
                  <h2>{STEPS[step]?.title}</h2>
                </div>
                {!(step === REVIEW && applied) && (
                  <p className="muted small">{STEPS[step]?.about}</p>
                )}

                {step === 0 && <Profiles setup={setup} disabled={busy} onChoose={choose} />}
                {step > 0 && step < REVIEW && (
                  <Items
                    items={setup.items.filter((i) => STEPS[step]?.kinds.includes(i.kind))}
                    disabled={busy}
                    onToggle={(item) => choose(toggled(setup.choices, item))}
                  />
                )}
                {step === REVIEW &&
                  (applied ? <Result {...applied} /> : <Review setup={setup} />)}
                {applying && (
                  <p role="status" className="muted">
                    {setup.commands.length > 0
                      ? "Writing files and installing packages. Keep this window open…"
                      : "Writing files…"}
                  </p>
                )}

                <footer className="step-foot">
                  <button
                    className="ghost"
                    onClick={() => setStep(step - 1)}
                    disabled={step === 0 || applying}
                  >
                    Back
                  </button>
                  {step < REVIEW ? (
                    <button className="primary" onClick={() => setStep(step + 1)}>
                      Next
                    </button>
                  ) : (
                    <button
                      className="primary"
                      onClick={() => apply(setup)}
                      disabled={busy || setup.blocked !== null || (count === 0 && !unsaved)}
                    >
                      {applying && "Applying…"}
                      {!applying && count > 0 && `Apply ${pluralise(count, "change")}`}
                      {!applying &&
                        count === 0 &&
                        (unsaved ? "Remember these choices" : "Nothing to apply")}
                    </button>
                  )}
                </footer>
              </section>
            </>
          )}
        </>
      )}
    </main>
  );
}

function Profiles({
  setup,
  disabled,
  onChoose,
}: {
  setup: MachineSetup;
  disabled: boolean;
  onChoose: (choices: SetupChoices) => void;
}) {
  const { choices } = setup;
  return (
    <div>
      {setup.profiles.map((profile, at) => (
        <label className="profile" key={profile.name}>
          <input
            type="checkbox"
            checked={at === 0 || choices.profiles.includes(profile.name)}
            // The first one is the base, which is what makes the others additions.
            disabled={disabled || at === 0}
            onChange={(event) =>
              onChoose({
                ...choices,
                profiles: event.target.checked
                  ? [...choices.profiles, profile.name]
                  : choices.profiles.filter((name) => name !== profile.name),
              })
            }
          />
          <span className="name">{profile.label || profile.name}</span>
          <span className="muted small">{profile.summary}</span>
        </label>
      ))}
    </div>
  );
}

const TONES = { none: "muted", add: "ok", update: "ok", remove: "bad", keep: "warn" } as const;

function Items({
  items,
  disabled,
  onToggle,
}: {
  items: SetupItem[];
  disabled: boolean;
  onToggle: (item: SetupItem) => void;
}) {
  if (items.length === 0) return <p className="muted">Nothing here for this machine.</p>;
  return (
    <ul className="setup-items">
      {items.map((item) => (
        <li key={item.id}>
          <span className="what">
            <span className="name">{item.name}</span>
            {item.ours && !item.yours && <span className="value muted">{item.ours}</span>}
          </span>
          <span className={`status ${TONES[item.act]}`}>{item.status}</span>
          <span className="act">
            {item.toggle && (
              <button
                className="ghost small"
                disabled={disabled}
                onClick={() => onToggle(item)}
                aria-label={`${item.name}: ${item.toggle.label}`}
              >
                {sentence(item.toggle.label)}
              </button>
            )}
          </span>
          {item.detail && <p className="more muted">{sentence(item.detail)}</p>}
          {item.yours && item.ours && (
            <dl className="more versus">
              <dt>yours</dt>
              <dd>{item.yours}</dd>
              <dt>setup</dt>
              <dd>{item.ours}</dd>
            </dl>
          )}
          {item.needs && item.chosen && (
            <p className="more warn">{item.needs} is not on this machine, so it cannot start.</p>
          )}
        </li>
      ))}
    </ul>
  );
}

const SIGNS = { add: "+", update: "~", remove: "-", none: "", keep: "" } as const;

function Review({ setup }: { setup: MachineSetup }) {
  return (
    <>
      {setup.changes.length === 0 ? (
        <p className="ok">This machine matches its setup.</p>
      ) : (
        <ul className="changes">
          {setup.changes.map((change) => (
            <li key={change.id}>
              <span className={`sign ${TONES[change.act]}`}>{SIGNS[change.act]}</span>
              <span>{change.summary}</span>
            </li>
          ))}
        </ul>
      )}
      {setup.warnings.map((warning) => (
        <p className="warn small" key={warning}>
          {warning}
        </p>
      ))}
    </>
  );
}

function Result({ result, after }: { result: SetupApplied; after: string[] }) {
  const failed = result.commands.filter((command) => !command.ok);
  const complete = failed.length === 0 && result.stale.length === 0;
  return (
    <div role="status">
      <p className={complete ? "ok" : "warn"}>
        {complete ? "This machine is set up." : "Not everything went in. Apply again to finish it."}
      </p>
      {failed.map((command) => (
        <div key={command.line}>
          <p className="bad small">{command.line} failed</p>
          <pre className="output">{command.output}</pre>
        </div>
      ))}
      {result.stale.map((path) => (
        <p className="warn small" key={path}>
          {tilde(path)} changed while this was running, so it was left alone.
        </p>
      ))}
      {result.backup && <p className="muted small">The originals are in {tilde(result.backup)}</p>}
      {after.length > 0 && (
        <>
          <h3>Left for you</h3>
          <ul className="left-for-you small">
            {after.map((line) => (
              <li key={line}>{line.replaceAll("`", "")}</li>
            ))}
          </ul>
        </>
      )}
    </div>
  );
}

function sentence(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}
