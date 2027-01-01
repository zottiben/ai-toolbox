# ai-toolbox

A portable, harness-agnostic toolkit that **complements** AI coding harnesses
(Claude Code, Codex, Pi, OpenCode) instead of wrapping them in process. **One copy of
everything that has content**, in the tool-agnostic places: `AGENTS.md`, `.mcp.json`,
and `.agents/{skills,hooks,mcp}`. Codex and Pi read those natively. Claude Code reads
neither `AGENTS.md` nor `.agents/`, so it gets pointers instead of copies - a one-line
`CLAUDE.md`, a `.claude/skills` symlink, and hook wiring that references the shared
scripts. Nothing is authored, or maintained, twice.

It's a **personal leverage tool.** Its only job is to make *you* faster and keep
*you* in control — encode durable knowledge once, scaffold it into any project in
minutes, and never let the tooling get in the model's way. It is not a framework
and it does not think it knows better than you.

**Contents:** [The 7 laws](#the-7-laws-how-we-keep-this-from-rotting)
· [Layout](#repository-layout) · [Quick start](#quick-start) · [Setting up a machine](#setting-up-a-machine) · [The CLI](#the-ai-toolbox-cli)
· [Knowledge files](#knowledge-files-agentsmd--claudemd--rulesmd) · [Templates](#templates)
· [Starters](#starters) · [Skills](#skills) · [Hooks](#hooks) · [MCP](#mcp)
· [Background automation](#background-automation) · [Examples](#examples)

## The 7 laws (how we keep this from rotting)

1. **Context budget is sacred.** Exactly one artifact loads always-on: the base
   charter. Everything else loads only where it's relevant.
2. **A skill is a recipe, not a program.** ~60-line cap. If it needs branching
   cathedrals, the model should decide, not the doc.
3. **One source of truth.** Author-once, read natively. No macro/include system,
   no "author A → generate B → drift."
4. **No custom orchestration.** Lean entirely on the harness's native subagents,
   planning, and todos.
5. **Never override the model's identity or judgment.**
6. **Build only for stacks actually in use** (on-disk *or* at-work). Nothing
   speculative.
7. **Inventory native capability first; build only in the gaps.**

## Repository layout

The product is an **authoring system**, not a pile of bespoke files. You point it
at any project and it produces the knowledge files you then fill in. Every section
below documents one directory — this README is the single doc for the whole repo.

```
ai-toolbox/
  install/install.sh   # one-time: `curl -fsSL https://zottiben.github.io/ai-toolbox/install.sh | sh`
  crates/              # the engine, in Rust - one implementation, three front ends
    ai-toolbox-core/     # catalogue, inventory, classify, doctor, worktrees, install, migrate
    ai-toolbox-ui/       # the board's server; the frontend bundle is compiled into it
    ai-toolbox/          # the CLI
    ai-toolbox-desktop/  # the same board in a window (Tauri)
  ui/                  # the board's React frontend (dist/ is committed - it is compiled in)
  bin/ai-toolbox       # a shim over the binary, so a clone still puts the command on PATH
  templates/           # blank, well-structured skeletons you fill in per project
    AGENTS.template.md   # canonical project knowledge (the source of truth)
    CLAUDE.template.md   # thin Claude Code adapter (@AGENTS.md)
    RULES.template.md    # OPTIONAL shared hard-constraints doc
    design/              # greenfield design-guide skeletons (concept, design-system, GDD, product-brief)
    feature-brief.md     # OPTIONAL crisp target for a feature/task
  starters/            # reusable, opt-in best-practice content (a library)
    base-charter.md      # universal norms — the one always-on artifact
    rules/               # rule snippets by stack (unity, go, react, expo, supabase, bun, …)
    agents/              # generic agent starters + an authoring template
  setup/               # what a machine gets: base.json, plus one file per profile
  skills/              # the tooling (portable playbooks + thin harness adapters)
    init/ capture/ lint/ agile-plan/ pre-pr/ audit/ babysit-pr/ screen-record-demo/
    jev-agents/ typesafe-ai/ (vendored) cli/
  mcp/                 # capability layer — registry, template, presets/ (ready configs)
  hooks/               # functional guardrails — shell hooks that ENFORCE the AGENTS.md rules
  pi/                  # Pi's extension that holds local models to the checks a frontier model runs unasked
  background/          # recurring/unattended automation — /loop & /goal guide, babysit-pr, GH Action
  examples/            # real AGENTS.md packs (a SaaS + a Unity game) — proof the format works
```

## Quick start

`ai-toolbox` is a library you pull *from*, not a dependency you install. One line
installs the command, the board and the catalogue; the **`ai-toolbox` CLI** then does
per-repo setup for you — no more hand-copying files or merging JSON. Nothing here is
all-or-nothing.

**Once per machine**
```bash
curl -fsSL https://zottiben.github.io/ai-toolbox/install.sh | sh
```
That is it. It puts the binary on your `PATH`, installs `ai-toolbox.app` on macOS, and
clones the catalogue to `~/.ai-toolbox/clone` — where a `git pull`, or a hook of your
own dropped in, changes what the tool offers with no re-install.

If you use Pi, set the machine itself up next, from **This machine** on the board or with
`ai-toolbox setup`. See [Setting up a machine](#setting-up-a-machine). For Claude Code and
Codex, `ai-toolbox base-charter` puts the always-on charter into each one's global config.

**Start here.** Open the board:
```bash
ai-toolbox ui       # or ai-toolbox.app, which is the same thing in a window
```
Every repo on this machine, with its state, what it has installed, what is broken and
whether its worktrees agree. Click a project to set it up, repair it or add to it —
every button shows you the exact file changes before it makes any of them.

**Which entry point?** They differ only in how much they decide for you:

| | Interactive | Writes knowledge files | Best for |
|---|---|---|---|
| `ai-toolbox ui` | the board | yes (skeletons) | the normal case, and any first run |
| `ai-toolbox init [--yes]` | one prompt | yes (skeletons) | you know what you want; `--yes` for unattended/CI |
| `ai-toolbox bootstrap [--yes]` | one prompt | no | adding tooling to a repo whose `AGENTS.md` already exists |
| `/toolbox-init` (skill) | model interviews you | yes (**authored**, not skeletons) | when you want the model to write `AGENTS.md` properly |

Only the skill actually *authors* `AGENTS.md` — the CLI drops a skeleton for you to fill
in. Install it once with `ai-toolbox skill init --user`. See first, install nothing?
`ai-toolbox recommend` (or `ai-toolbox status` for what's already there).

Every per-repo command auto-detects which harnesses are initialised (`~/.claude`,
`~/.codex`, `~/.pi`); `--harness claude|codex|pi|both|all`, or a comma-separated list
like `--harness claude,pi`, overrides it.

**Per repo — take one piece at a time.** Every command is idempotent; run it from
the repo (or add `--repo <path>`):

| Want… | Run | Details |
|---|---|---|
| The whole thing, guided | `ai-toolbox ui` | [Quick start](#quick-start) |
| Project knowledge | `ai-toolbox init` (or the `/toolbox-init` skill to author by interview) | [Templates](#templates) |
| To collapse an older layout | `ai-toolbox migrate` (`--dry-run` first) | [What lands in your repo](#what-lands-in-your-repo) |
| Enforced guardrails | `ai-toolbox hooks` | [Hooks](#hooks) |
| An MCP (Supabase, Chrome…) | `ai-toolbox mcp supabase context7` | [MCP](#mcp) |
| Helper skills | `ai-toolbox skill pre-pr capture` (or `--user` for everywhere) | [Skills](#skills) |
| Stack rule snippets | `ai-toolbox rules go react` (prints them to inline into `AGENTS.md`) | [Starters](#starters) |
| A greenfield design guide | `cp -r templates/design <repo>/design/` and fill the skeletons | [Templates](#templates) |

Start small: an `AGENTS.md` + `ai-toolbox hooks` already puts you ahead.

## Setting up a machine

Everything else here configures a repo. `ai-toolbox setup` configures your own Pi: its
settings, packages, user-level MCP servers, global instructions and skills, and the
[checks for local models](#local-models-in-pi).

```bash
ai-toolbox setup                            # guided, five steps, asks before it writes
ai-toolbox setup --profile work --yes       # the same without questions, for a script
ai-toolbox setup status                     # every item, and what would change
```

The board has the same steps under **This machine**.

**Profiles.** Every machine gets `setup/base.json`. Any other file in `setup/` is a
profile a machine can add, for what only that kind of machine needs - `work` holds the
ClickUp, Datadog, Figma and Herd servers. The choice is remembered, and leaving a profile
takes its items away again.

**What it will not do.** It remembers what it installed, in `~/.ai-toolbox/setup.json`,
so it can tell these apart:

| On this machine | What setup does |
|---|---|
| what it installed, unchanged | updates it when the catalogue moves on, removes it when its profile goes |
| something you edited | keeps yours, and shows both |
| something you removed | leaves it out |
| something it did not install | leaves it, and offers to remove it if it belongs to a profile you do not use |

Settings merge value by value, so adding a model to `compaction` does not make the whole
of `compaction` yours. To change one of these decisions, pick the item in the guided
steps, or pass its id to `--accept` or `--skip`. Everything replaced or removed is copied
to `~/.ai-toolbox/backups/` first.

**The other way.** `ai-toolbox setup save`, or **Save from this machine** on the board,
lists what this machine has and the catalogue does not. `ai-toolbox setup save mcp:name
--to work` writes it into the catalogue for you to read, commit and push, and makes the
profile if there is none of that name. **This repo is public, so the setup holds nothing private.**
Save refuses literal credentials and paths in a home directory, but it cannot recognise
everything that should stay private, so read the diff. Rules for one employer or one repo
belong in that repo's `AGENTS.md`.

**Left to other tools.** `aip setup` installs the `ai-planner` skill and rules, and
file-sql's own installer adds its skill. A copy here would only drift from them.

## What lands in your repo

One copy of everything that has content, in the tool-agnostic places. Per-harness
directories hold **pointers and generated output only** - nothing you maintain by hand,
nothing to keep in sync.

```
AGENTS.md                 instructions            Codex + Pi read natively
.mcp.json                 MCP servers             Claude Code + Pi read natively
.agents/skills/<name>/    skills                  Codex + Pi read natively
.agents/hooks/*.sh        hook scripts            referenced by both wirings
.agents/mcp/*.sh          .env helpers            referenced by every harness

CLAUDE.md                 one line: @AGENTS.md    Claude Code doesn't read AGENTS.md
.claude/skills            symlink -> ../.agents/skills
.claude/settings.json     hook wiring only
.codex/config.toml        generated: MCP tables + hook wiring
.pi/mcp.json              complete definitions for native Pi MCP (Pi 0.99+)
.pi/mcp-adapter.json      adapter-only settings and overrides (optional adapter)
```

Why the split is shaped this way, verified against the current releases rather than
assumed:

| | reads `AGENTS.md` | reads `.agents/skills` | reads `.mcp.json` |
|---|---|---|---|
| Claude Code 2.1.220 | no | no (but follows a symlink) | yes |
| Codex 0.144.1 | yes | yes | no |
| Pi 0.84.1 + adapter | yes | yes | yes |

Claude Code is the only holdout on the tool-agnostic paths, and there is no setting to
change it - the feature requests for both `AGENTS.md` and configurable skill paths are
closed unimplemented. The symlink and the `@AGENTS.md` import are what keep it on one
source anyway.

The direction of that symlink is not arbitrary: **Codex does not follow a symlinked
`.agents/skills`** ([openai/codex#11314](https://github.com/openai/codex/issues/11314)),
so the canonical directory has to be the real one and `.claude/skills` the link. Two more
things worth knowing: **Codex ignores project `.codex/` entirely until you trust the
project**, and Pi likewise loads `.agents/skills` only after you trust the project folder.

**Coming from an older layout?** `ai-toolbox migrate` folds the per-harness copies into
`.agents/`, re-points `settings.json` / `config.toml` / `.mcp.json` at them, replaces
`.claude/skills` with the symlink, and regenerates the Codex tables. It is idempotent,
and `--dry-run` prints the whole plan first. The board offers it automatically
when it spots the old shape.

## The `ai-toolbox` CLI

The deterministic setup engine for the whole toolkit. Instead of hand-copying files
and merging JSON, you run one idempotent command — and the CLI, the board and the
desktop app are all the same engine, so none of them can disagree with the others.

**Install**

```sh
curl -fsSL https://zottiben.github.io/ai-toolbox/install.sh | sh
```

That puts the `ai-toolbox` binary on your `PATH`, installs `ai-toolbox.app` on macOS,
and clones the **catalogue** to `~/.ai-toolbox/clone`. The catalogue is a git clone on
purpose: the hooks, presets and skills are read from disk at run time, so `git pull`
updates what the tool offers and anything you add yourself appears in
`ai-toolbox list`. `--from-source` builds with cargo instead of downloading a release;
`AI_TOOLBOX` overrides where the catalogue is read from.

**Update**

```sh
ai-toolbox update --check       # latest stable version and what would be replaced
ai-toolbox update               # download, verify and install the newer release
```

Or click **Check for updates** at the bottom of the board's sidebar, then confirm
**Install**. Checking is explicit, read-only and never installs automatically.
`--dry-run` is equivalent to `--check`; both support `--json`. Offline/network errors
are reported, not mistaken for “up to date”. Equal or older releases are not installed.

Updates use the same release installer as first-time installation, pinned to the
version you checked. SHA-256 verification is required before replacement. The running
CLI is replaced in place; on macOS an existing `/Applications/ai-toolbox.app` is
updated too. Updating from a macOS app updates that bundle at its current location.
Quit and reopen the app, or stop and restart `ai-toolbox ui`, afterwards — reloading
the browser tab does not restart the server.

The managed catalogue clone is fast-forwarded only: local edits and additions are
never reset or cleaned, and a failed fast-forward is reported as a warning. An
explicit/working catalogue checkout is left untouched. A checkout shim keeps pointing
at the same compiled binary; updating replaces that build with a release, **not**
your source files. Rebuild with cargo instead if you want to keep running local code.
Installed project hooks, skills and configuration are not changed by self-update.

Updates never prompt for sudo from the board: destinations must be writable. Linux
AppImage/.deb desktop installations should use their download/package manager; the
Linux CLI and browser board support the update command. To get this command on an
older installation that does not have it yet, re-run the one-line installer once.

| Command | Does |
|---|---|
| `ai-toolbox ui` | **The board.** Every repo on this machine in one window: what each has installed, what is broken, what its worktrees are missing, and a catalogue you can click. Every button shows the file changes before it makes them. |
| `ai-toolbox setup [--profile <name>]` | Set up Pi on this machine, guided: settings, packages, MCP servers, instructions and skills. `status` shows every item; `save` puts something from this machine into the catalogue. See [Setting up a machine](#setting-up-a-machine). |
| `ai-toolbox update [--check]` | Check for and install the latest stable ai-toolbox release. No repo required; `--check` and `--dry-run` write nothing. Also available in the board's sidebar. |
| `ai-toolbox projects` | The same list in the terminal. `projects scan` finds the repos under `~/src`; `projects forget` drops one without touching its files. |
| `ai-toolbox doctor [--fix]` | What is wrong here, named by consequence rather than symptom. `--fix` repairs what it safely can and never touches a local edit. |
| `ai-toolbox worktrees [--sync]` | Every worktree against the main one. Nothing this tool writes is tracked by git, so a new worktree starts with none of it; `--sync` copies it across and never deletes. |
| `ai-toolbox init [--yes\|--dry-run]` | Scaffold `AGENTS.md`/`CLAUDE.md`, then bootstrap the tailored functional layer. The unattended per-repo entry point. |
| `ai-toolbox bootstrap [--yes\|--dry-run]` | Just the functional layer — detect the stack, show a tailored set, install each group you confirm. |
| `ai-toolbox recommend` | Print the recommended set for this repo (read-only). |
| `ai-toolbox status` | What's installed here — the canonical layer, then each harness's pointers; flags a legacy layout. |
| `ai-toolbox migrate [--dry-run\|--no-symlink]` | Fold an older per-harness layout into `.agents/` and re-point every config at it. Idempotent. |
| `ai-toolbox list` | Everything the toolbox offers (hooks · presets · skills · rules). |
| `ai-toolbox hooks [name...]` | Copy hook scripts **once** into `.agents/hooks/` + wire them into Claude `.claude/settings.json` and/or Codex `.codex/config.toml` `[hooks]` (default: all). |
| `ai-toolbox mcp <preset...>` | Merge MCP preset(s) into `.mcp.json` (the source of truth), add Pi's knobs, generate `.codex/config.toml` `[mcp_servers.*]`; prints required secrets; auto-drops helper scripts a preset needs. |
| `ai-toolbox skill <name...> [--user]` | Install skill(s) into `.agents/skills/` and link `.claude/skills` at it (add `--user` for the `~/` equivalents, `--no-symlink` to copy instead). A group name like `cli` installs each child. |
| `ai-toolbox rules <stack...>` | **Print** rule snippets to inline into `AGENTS.md` (nothing is written). |
| `ai-toolbox with-dotenv` | Drop the `.env` loader into `.agents/mcp/`. |
| `ai-toolbox pi-init` | Set Pi up once per machine: install `pi-mcp-adapter` where Pi has no built-in MCP, and link the [extension for local models](#local-models-in-pi) into `~/.pi/agent/extensions/`. |
| `ai-toolbox base-charter` | Append the always-on charter to each detected harness's global config — `~/.claude/CLAUDE.md`, `~/.codex/AGENTS.md`, `~/.pi/agent/AGENTS.md` (once per machine). |
| `ai-toolbox --help` | The full list. |

**Notes.** `--repo <path>` targets another repo (default: current dir).
`--harness claude|codex|both` picks which harness(es) to write for; by default it
**auto-detects** which homes exist (`~/.claude`, `~/.codex`, or repo-local
`.claude`/`.codex`) and installs for those, falling back to Claude when neither is
present. Every command is idempotent — hooks dedupe, MCP servers overwrite by name,
`base-charter` is marker-guarded. `--dry-run` shows the plan and writes nothing, and
`--json` gives the same answer machine-readably. It writes only the target
repo's `.claude/` + `.mcp.json` and/or `.codex/` + `.agents/skills/` (and the global
charter file for `base-charter`); `setup` writes only Pi's own configuration and
`~/.agents/skills/`, and self-update instead replaces the application and
refreshes its managed catalogue. It never writes a real secret. What it *can't* do
for you: export MCP secrets, complete OAuth (`/mcp` / `codex mcp login`), restart the
harness — it prints those follow-ups after an install.

## Knowledge files: AGENTS.md · CLAUDE.md · RULES.md

Three files with non-overlapping roles:

- **`AGENTS.md`** — the single source of truth. Stack, layout, commands, hard
  rules. Cross-harness (Codex + OpenCode native; Claude Code via the adapter).
- **`CLAUDE.md`** — thin. Default is literally `@AGENTS.md`, plus optional
  Claude-only notes. Kept near-empty so it can't drift.
- **`RULES.md`** — **opt-in.** Only worth it for hard constraints shared across
  projects or read by humans/CI too; then `AGENTS.md` imports it. Otherwise skip
  it — no empty stubs.

The **base charter** (`starters/base-charter.md`) is the one always-on artifact. It
goes in each harness's *global* config (`~/.claude/CLAUDE.md` import,
`~/.codex/AGENTS.md`, OpenCode global), on every machine you clone this onto —
`ai-toolbox base-charter` appends it to each harness home it detects (the charter is
harness-neutral prose, so the same text serves all of them).

## Templates

Blank, well-structured skeletons you copy into a repo and fill. Nothing is
generated — once copied, the file is yours (no regeneration pipeline, no drift). The
fastest path is `ai-toolbox init` (or the `/toolbox-init` skill), which does the
`AGENTS.md` + `CLAUDE.md` step for you, stack-aware; reach for the raw templates
when you'd rather write by hand.

| Template | Copy to | Then |
|---|---|---|
| `AGENTS.template.md` | `<repo>/AGENTS.md` | fill stack / layout / commands / hard-rules; inline relevant `starters/rules/*`. |
| `CLAUDE.template.md` | `<repo>/CLAUDE.md` | usually just `@AGENTS.md` (the Claude Code adapter). |
| `RULES.template.md` | `<repo>/RULES.md` | **OPTIONAL** — only for constraints shared across projects or read by humans/CI. |
| `feature-brief.md` | `<repo>/docs/<feature>.md` | **OPTIONAL** crisp target for a big or fuzzy task. Not a gate. |
| `design/` | `<repo>/design/` | greenfield design guide — see below. |

### The design layer (greenfield)

Upstream, design-first artifacts a *greenfield* project needs before there's code to
harvest. Fill them yourself or with Claude Design; keep each lean (a compass, not a
novel). `ai-toolbox init`'s greenfield mode scaffolds these and writes a thin
`AGENTS.md` whose **Design** section points at them.

| Template | For | Captures |
|---|---|---|
| `concept.md` | any project | vision, core loop, pillars + anti-pillars, scope/non-goals, MVP tiers |
| `design-system.md` | any project with UI | brand voice + colour/type/spacing tokens, components, usage rules |
| `system-gdd.md` | games | per-system deep dive (rules, formulas, edge cases, tuning, acceptance) |
| `product-brief.md` | sites & SaaS | problem, users/JTBD, flows, screens & states, requirements |

Two life-stages, one body of knowledge: **greenfield**, the design guide leads and
code follows it; **brownfield**, as code lands, conventions graduate into `AGENTS.md`
hard rules and `design-system.md` tokens graduate into a code conformance gate (as
in the `relik` example). *The artifact shapes, not the machinery* — no approval
gates, no review swarms; just good skeletons.

## Starters

Reusable, **opt-in** best-practice content — a library you pull from and then edit.
Nothing here is mandatory or always-on.

- **`base-charter.md`** — universal engineering norms; the one always-on artifact.
  `ai-toolbox base-charter` appends it to `~/.claude/CLAUDE.md` (once per machine;
  Codex: append to `~/.codex/AGENTS.md`).
- **`rules/`** — lean per-stack snippets of the non-obvious footguns. Available:
  `typescript` · `go` · `react` · `expo` · `supabase` · `bun` · `vue` · `laravel`
  · `aws` · `unity`. These are **not** installed as files — you **inline** the
  relevant bullets into a project's `AGENTS.md`, deleting what doesn't apply.
  `ai-toolbox rules <stack…>` prints them; `ai-toolbox init` inlines the matching
  ones automatically. Seeds, not gospel — keep each short.
- **`agents/`** — generic subagent starters + `AGENT.template.md`, and one worked
  example (`convention-reviewer.md`, reviews a diff against the project's own
  `AGENTS.md` rules). Copy one into `<repo>/.claude/agents/<name>/AGENT.md` (or
  `~/.claude/agents/`) and customize.

**When NOT to build an agent (the important part).** Your harness already ships
`/code-review`, `/security-review`, `/verify`, `/run`, plus native subagents. A
custom agent earns its place only when it needs an **isolated context**, is a
**distinct review lens** native review doesn't apply, or is a **project-specific
specialist**. If a native tool does the job, use the native tool. Keep the folder
small — a roster of agents is how frameworks rot.

## Skills

Portable markdown skills (`<name>/SKILL.md` — YAML frontmatter + a short body).
Each becomes a `/slash-command` and is auto-selected by its `description`.

| Skill | Does |
|---|---|
| `init` | scaffold a project's `AGENTS.md` + bootstrap the functional layer (stack-aware, greenfield + brownfield) |
| `capture` | turn a correction into a permanent `AGENTS.md` rule (the flywheel) |
| `lint` | health-check a knowledge file for drift/bloat |
| `slim` | debloat a bloated `AGENTS.md` — extract procedural content into its own skill, condense verbose rules (losing no constraint), relocate misplaced content to its right home. The fix for what `lint` diagnoses |
| `handoff` | checkpoint before you clear/compact the context — commit + push + certify green + refresh a committed `HANDOFF.md` so a fresh session resumes exactly where you left off |
| `agile-plan` | plan like a product and engineering team - outcome grounded in the code, one user story per PR with acceptance criteria and a demo, tasks with an owner, stacked only where a story needs an earlier one's code |
| `pre-pr` | run the project's real checks + native review before you push |
| [`cross-vendor-review`](skills/cross-vendor-review/SKILL.md) | opposing-vendor second opinion for reviews and pre-PR checks; choose a model pair or select strength from complexity, risk and confidence evidence. Fresh context, no tools, scaled reasoning/budgets and visible usage |
| `audit` | self-audit the whole toolbox for drift |
| `babysit-pr` | shepherd a PR to green, triaging each item |
| `screen-record-demo` | record a short demo of a running web UI — drives the page over CDP with a synthetic cursor, captures the viewport (agent browsers are headless, so `screencapture` sees nothing), converts to mp4 without ffmpeg, verifies the file actually captured |
| `jev-agents` | build agents and harnesses on Jev, TypeSafe's System One model - model routers, tool-call gates, autonomous decision loops, RAG passage filters. Carries the verified request/response contract (`reference.md`) and four worked shapes (`recipes.md`) so the integration isn't invented |
| `typesafe-ai` | TypeSafe's **official** skill, vendored verbatim from [typesafe-ai/skills](https://github.com/typesafe-ai/skills) (MIT). Covers the API surface and the live cookbook index; pairs with `jev-agents`, which covers the architecture on top. See `skills/typesafe-ai/UPSTREAM.md` for the pinned commit and the refresh command - never hand-edit the vendored files |
| `feature-demos` | plan, record and deliver a short, verified demo of a finished feature |
| `find-skills` | find an installable skill for a task. Vercel's own, vendored verbatim from [vercel-labs/skills](https://github.com/vercel-labs/skills) (MIT) - see `skills/find-skills/UPSTREAM.md`, and never hand-edit it |
| `morgo-cs-tropes` | review a diff for code smells and design pitfalls, with evidence, and leave justified patterns alone |
| `repair-pi-extension-compatibility-warnings` | repair Pi's extension, MCP and duplicate-skill warnings without hiding them |
| `cli/*` | CLI-wrapper skills — `fly`, `gh`, `supabase`, `eas`, `aws` |

`SKILL.md` (`name` + `description` frontmatter) is a **cross-agent standard** — the
same folder works in Claude Code, Codex, and Pi unmodified. Install with `ai-toolbox
skill <name…>`: the folder lands **once** in `.agents/skills/` (or `~/.agents/skills/`
with `--user`), which Codex and Pi read natively. Claude Code only ever looks in
`.claude/skills/`, but it *follows that path when it is a symlink* (verified on
2.1.220), so the CLI points `.claude/skills` at `../.agents/skills` rather than keeping
a second copy. `--no-symlink` copies instead, for filesystems where symlinks are
awkward. Pi loads a project's `.agents/skills/` only after you trust the project folder
at its first-run prompt. A group name like `cli` installs each child. Codex can add an optional `agents/openai.yaml` inside a skill
folder for its own UI metadata; the toolbox skills don't need one, and any
Claude-only frontmatter is simply ignored by Codex.

### Review model and invocation preferences

Ask for a pair such as `gpt-6-sol,claude-opus-5-5`, or in Pi run:
`/skill:cross-vendor-review --model gpt-6-sol,claude-opus-5-5`.
The helper accepts `--model` or `-m`. Pair order does not matter: a Claude author
gets the OpenAI reviewer, and an OpenAI author gets the Claude reviewer.
A single exact model ID is also accepted, but only from the opposing vendor.

Preferences use this order:

1. Task: `--model` / `-m`.
2. Project: `--project-model` or `CROSS_VENDOR_REVIEW_PROJECT_MODEL` in the project
   harness environment. The skill forwards a pair from project instructions using
   `--project-model`; the helper does not parse instructions or load `.env` files.
3. Global: `CROSS_VENDOR_REVIEW_MODEL` in the harness environment.
4. Automatic: assess the implementation using the
   [confidence and risk rubric](skills/cross-vendor-review/references/assessment.md).

For example, set `CROSS_VENDOR_REVIEW_MODEL=gpt-6-sol,claude-opus-5-5` globally,
then use a project preference or task flag where needed. The winning preference
replaces lower-priority preferences; it does not merge them or bypass vendor routing.
Unlike v0.4.0, the actual author model is required even with a preference. Unknown
authors, same-vendor choices, duplicate vendors and unavailable models fail explicitly.

Without a preference, Sol/Opus with high reasoning is the default for complex,
risky or uncertain work. Luna/Haiku with medium reasoning is used only when low
complexity, low risk and all four confidence checks are supported by evidence.
The 0-4 score counts requirements, tests, coverage and familiarity evidence; it is
not a probability of correctness. The caller supplies an assessment JSON file,
and the helper validates it without making an extra classification model call.
Missing assessment means strong review. The output includes the chosen model,
preference source, score, evidence and selection rationale.

Light review has a 64 KiB packet limit, 4,096-token output target and two-minute
deadline. Strong review has 256 KiB, 16,384 tokens and ten minutes. Explicit stronger
models receive the strong budget, not forced low effort. An explicit lightweight
model on a strong assessment is flagged but not silently replaced. Codex does not
enforce the output-token request; its deadline is the hard bound. Verify findings
before making changes; uncertainty or a model's confidence is not itself a defect.

Automatic selection is enabled for normal reviews. To keep it manual-only:

- **Claude Code:** set `"skillOverrides": {"cross-vendor-review": "user-invocable-only"}`
  in your [settings](https://code.claude.com/docs/en/skills#override-skill-visibility-from-settings).
- **Pi:** set `disable-model-invocation: true` in the installed skill's `SKILL.md`
  frontmatter. `/skill:cross-vendor-review` remains available.
- **Codex:** set `policy.allow_implicit_invocation` to `false` in the installed
  skill's `agents/openai.yaml`. Explicit `$cross-vendor-review` still works.

These are user preferences, not restrictions imposed by the shared skill.

## Hooks

Where the toolkit stops being advisory: your `AGENTS.md` *tells* the model the
rules; a hook *enforces* them — deterministically, every time. **Both harnesses run
these:** the scripts read the tool call from stdin JSON (`tool_name` / `tool_input`),
block with **exit code 2** + a stderr reason, and inject context via
`hookSpecificOutput.additionalContext` — a contract Claude Code and Codex share. The
same script lives once in `.agents/hooks/` and both harnesses are pointed at it - both
take an arbitrary command path, so there is nothing to copy: Claude Code via
`${CLAUDE_PROJECT_DIR}/.agents/hooks/…` in `settings.json`, Codex via a cwd-relative
`.agents/hooks/…` in `.codex/config.toml` `[hooks]`. Pi has no shell-hook mechanism at
all (its extensions are TypeScript), so hooks are a two-harness feature.

| Script | Event | Does |
|---|---|---|
| `format-on-edit.sh` | PostToolUse (Write\|Edit) | formats the edited file with the project's own prettier/eslint/gofmt/ruff. Never blocks. |
| `guard-irreversible.sh` | PreToolUse (Bash) | blocks release-tag pushes (billed builds), force-push, `rm -rf`, secret-file reads. |
| `protect-generated.sh` | PreToolUse (Write\|Edit) | blocks edits to generated files (regenerate from source instead). |
| `conventional-commit.sh` | PreToolUse (Bash) | enforces Conventional Commits on `git commit -m`. |
| `session-context.sh` | SessionStart | injects branch / uncommitted count / last commit so a session starts oriented. |

Install with `ai-toolbox hooks` (copies the scripts + `_lib.sh` and wires only their
entries; needs `jq` or `python3`). Confirm with `/hooks` in Claude Code, or by
reviewing + trusting the hook the first time you run `codex`. **One honest Codex
caveat:** Codex names its shell tool `Bash` (so `guard-irreversible` +
`conventional-commit` fire) and `SessionStart` fires, but edits go through
`apply_patch`, whose hooks are still maturing upstream ([codex#16732]) — so the
`Write|Edit` hooks (`format-on-edit`, `protect-generated`) are wired with the correct
matcher but won't reliably fire on Codex until that lands. They work fully on Claude Code.

[codex#16732]: https://github.com/openai/codex/issues/16732

**Tune them** — the patterns are starters: `guard-irreversible.sh`'s release-tag
block is opt-in (drop it where it doesn't apply); `protect-generated.sh` reads
`GENERATED_GLOBS` (pipe-separated regex) to override its defaults. **Safety:** hooks
run arbitrary shell with your permissions on every matching action — read a script
before enabling it, and keep them fast (they're in the critical path).

### Local models in Pi

A frontier model runs the project's formatter and tests before it pushes, and reads
JSON with `jq`, without being told. A local model mostly does not. `pi/ai-toolbox.ts`
is a Pi extension that holds a local model to those checks, and that does nothing at
all for any other model. `ai-toolbox setup` links it into `~/.pi/agent/extensions/`
from the catalogue, so whatever updates the catalogue updates the extension too, and
`ai-toolbox pi-init` does only that part. ai-local writes its own version for the models
it serves, so setup leaves this one out where ai-local's is present.

For a local model it:

- holds a `git push` once while files have changed since the tests last passed (a
  linter or a build alone does not count), and says how to go on;
- holds Python over JSON once per command while `jq` is installed;
- gives a prompt that ends with untested changes one more turn to run the checks;
- runs its shell commands with git's editors set, because Pi's shell has no terminal
  and an editor git opens would wait forever;
- adds the checks a frontier model runs unasked to its system prompt.

Every hold fires once and can be passed by sending the same call again, so a project
with no tests is never stuck. A model is **local** when Pi's own `llama.cpp` provider
serves it, wherever that server runs, or when its `baseUrl` is this machine, a private
network or a `.local` name. LM Studio and Ollama count under any provider name. A
provider Pi ships is never local, even behind a proxy on `localhost`. To turn it off,
delete the link.

## MCP

How the model reaches systems it otherwise can't touch. This layer version-controls
**which MCPs you use, when to reach for each, and how to wire them**. It stores **no
secrets** — server definitions carry `${ENV_VAR}` placeholders; real tokens stay in
your environment.

**The registry — when to reach for which:**

| MCP | Reach for it when… |
|---|---|
| **chrome-devtools** | debugging a web page — DOM/console/network, perf traces, Lighthouse, screenshots. The web "see it actually work". |
| **claude-in-chrome** | you need a real Chrome you're logged into — authenticated flows, apps behind a login, acting as yourself. |
| **figma** | implementing a design — pull frames, measurements, colours, tokens. Feeds the design-system layer. |
| **clickup** | pulling ticket/task context into the work, or updating status. The planning source of truth. |
| **mobile** | verifying an Expo / React Native change on an Android emulator or iOS simulator — run, tap, type, screenshot. The mobile "see it work". |
| **unity** | game dev — drive the editor, enter play mode, run tests, inspect the scene. The game "see it work". |

The through-line: prefer the MCP that lets you *verify the real thing*
(chrome-devtools / mobile / unity), *pull source-of-truth context* (figma /
clickup), or *act as the user* (claude-in-chrome). A project's `AGENTS.md` should
name which to use.

**`.mcp.json` is the repo's MCP source of truth.** Claude Code reads it natively, and so
does Pi's adapter - a repo with a `.mcp.json` and no `.pi/` directory at all connects
fine (verified). `ai-toolbox mcp` merges the presets into that one file, adds Pi's two
knobs to it (`lifecycle`, `directTools` - unknown keys that Claude Code ignores), and
only then derives what cannot be shared:

- **`.codex/config.toml`** is *generated output*. Codex cannot read `.mcp.json`
  (verified against 0.144.1), so its `[mcp_servers.<name>]` tables are produced from the
  same source: a `${VAR}` env secret becomes `env_vars = ["VAR"]` (host-env passthrough),
  a `${VAR}` in args becomes a `with-dotenv.sh` wrap that expands it at launch, and a
  remote `headersHelper` becomes `bearer_token_env_var` (with a printed caveat - see
  below). Re-running the command regenerates it; don't hand-edit it.
- **`.pi/mcp.json`** holds complete translated definitions for Pi's built-in MCP
  (Pi 0.99+), which does not read shared `.mcp.json` files. Native exposure defaults to
  `deferred`, except the small Context7/Excel set.
- **`.pi/mcp-adapter.json`** holds adapter-only overrides, such as a `!command` header
  that Claude would otherwise send literally. The optional adapter continues to read
  shared `.mcp.json`. Native files never receive adapter-only settings. `migrate`
  moves obsolete adapter keys without deleting valid native definitions.

Global scopes still exist if you want them (`~/.claude.json`, `~/.codex/config.toml`,
`~/.pi/agent/mcp.json`); the toolbox works per repo.

**Two rules the research made clear.** (1) **Adopt, don't rebuild** — if a service
ships an official MCP, use it; only *build* one when no CLI exists and the API is
proprietary. (2) **Few, not a fleet** — MCP tool schemas load *before* any work (a
heavy server can cost 40–55k tokens up front), so install per-repo only what that
repo needs, and prefer a **CLI + skill** (`skills/cli/`) when a CLI already exists.

**Presets** (`mcp/presets/`) are ready-to-drop, mergeable configs. `ai-toolbox mcp
<preset…>` merges them into `.mcp.json`, prints the secrets they expect, and reminds
you to `/mcp`:

| Preset | Source | Secrets | Use for | Caveat |
|---|---|---|---|---|
| `supabase` | official `supabase/mcp` | `SUPABASE_ACCESS_TOKEN`, `SUPABASE_PROJECT_REF` | schema, migrations, `get_advisors` (RLS/security lint) | ⚠️ documented RLS-bypass exfiltration risk — **`--read-only`, dev/staging only, NEVER prod** |
| `context7` | official Upstash | none | version-correct library docs — kills hallucinated APIs | cheapest high-ROI install |
| `chrome-devtools` | official Google | none | CWV / Lighthouse / network / perf | profiling, not e2e |
| `playwright` | official Microsoft | none | a11y-tree e2e automation ("does it work") | pairs with chrome-devtools |
| `mobile` | `mobile-next/mobile-mcp` (`@mobilenext/mobile-mcp`) | none | drive an Android emulator **or** iOS simulator (also real devices) — screenshot, tap, type, swipe, inspect UI; the mobile "see it actually work" | Node ≥ 22; Android needs Platform Tools + SDK, iOS needs Xcode (macOS); telemetry disabled in preset |
| `clickup` | official ClickUp (remote) | OAuth via `/mcp` | pull ticket/task context, update status | install only where ClickUp is the planning source of truth |
| `figma` | official Figma (remote) | OAuth via `/mcp` | pull design context; create/edit Figma content on supported plans | Starter/View seats get 6 read tool calls/month; higher seats use API-style rate limits |
| `datadog` | official Datadog (remote) | OAuth via `/mcp` | logs, traces, monitors and incidents | install only where Datadog is in use |
| `herd` | Laravel Herd (stdio) | none | local sites, PHP versions and services | needs Herd, which is macOS and Windows only |
| `ai-planner` | `aip serve` (stdio) | none | build plans kept in a database rather than in files | needs `aip` |
| `file-sql` | `file-sql serve` (stdio) | none | find code by lexical and structural search | needs `file-sql` |
| `skelly` | `skelly mcp` (stdio) | none | read and answer Skelly review comments | needs Skelly |
| `excel` | `@negokaz/excel-mcp-server` | none | read and write `.xlsx` files | reads pages of 4,000 cells |
| `figma-framelink` | `GLips/Figma-Context-MCP` (stdio) | `FIGMA_API_KEY` | API-key fallback for design context | distinct server name, so it can coexist with official `figma` |
| `expo` | official Expo (remote) | OAuth via `/mcp` | EAS build triage, TestFlight crash/review, RN DevTools | covers much of an "App Store Connect" need |
| `sentry` | official Sentry (remote) | OAuth via `/mcp` | crash RCA (Seer) in-editor | stdio alt: `npx @sentry/mcp-server` |
| `pixellab` | official PixelLab (remote) | `PIXELLAB_API_TOKEN` (in repo `.env`) | generate pixel-art characters, animations, tilesets (4/8-dir sprites, isometric, terrain) - game-art asset gen | Claude uses `headersHelper`; Pi runs the same helper as a `!command` header; Codex requires an exported token; game/pixel-art only |
| `unity` | `CoplayDev/unity-mcp` | none | drive the Unity Editor — scenes, GameObjects, play-mode, run tests, edit scripts; the game "see it actually work" | needs `uv` + the MCP-for-Unity package; `--directory` defaults to the **macOS** server path (see note) |

> **Unity setup.** The `unity` preset needs the MCP-for-Unity package in your project
> (Unity → Package Manager → *Add from git URL* →
> `https://github.com/CoplayDev/unity-mcp.git?path=/MCPForUnity#main`) plus
> [`uv`](https://docs.astral.sh/uv/). The preset's `--directory` points at the **macOS**
> default server path (`~/Library/Application Support/UnityMCP/UnityMcpServer/src`); on
> Linux/Windows or a custom install, run *Window → MCP for Unity → Configure All Detected
> Clients* — it detects Claude Code and writes the exact path for you.

**Adopt these too:** **Postgres MCP Pro** (`crystaldba/postgres-mcp`, needs
`DATABASE_URI` — avoid the archived `server-postgres`, unpatched SQLi), **GitHub**
(official — scope its toolsets, or just use `gh` + `skills/cli/gh`), and **Resend**
(only for real broadcast management). Package names/flags evolve — verify against each
server's upstream README before trusting a preset.

**Secrets from a root `.env`.** `${VARS}` in a config resolve from the environment
Claude Code was *launched* with — it does **not** auto-load a repo `.env`, and an
unset `${VAR}` with no default makes it fail to parse the config. So a token that
lives only in `.env` needs a bridge, and it differs by transport:

- **stdio servers** — run through **`with-dotenv.sh`** (`ai-toolbox with-dotenv`, or
  `ai-toolbox mcp` drops it automatically for presets that use it): it loads `.env`
  at launch, then execs the server. Set the server's `command` to
  `.agents/mcp/with-dotenv.sh` and put the real command after a `--`; `--need VAR`
  documents + requires a var, `--env-file` picks another file, `--set TGT=SRC` remaps
  a per-env token name. **This is the canonical form for every secret-bearing stdio
  preset**, precisely because it behaves the same in all three harnesses - which is what
  lets one `.mcp.json` entry serve all of them.
- **remote HTTP servers** — there's no local process to wrap, so a static
  `Authorization: Bearer ${VAR}` header can't read `.env`. Use **`headersHelper`** — a
  command Claude Code runs at *connect time* whose JSON stdout becomes the request
  headers. **`dotenv-header.sh`** does this: `"headersHelper": ".agents/mcp/dotenv-header.sh
  PIXELLAB_API_TOKEN"` reads the token from `.env` and emits `{"Authorization":"Bearer …"}`.
  `ai-toolbox mcp` drops the helper automatically (see the `pixellab` preset). Needs a
  recent Claude Code (`headersHelper`, ≥ v2.1.193); it runs arbitrary shell, so it
  executes only after you accept the workspace-trust prompt. Pi has no `headersHelper`
  but runs any header value starting with `!` as a command, so the same script covers it
  with `--raw` (which prints the bare value instead of a JSON object).

**On Codex the `.env` bridge differs.** `with-dotenv.sh` works identically - Codex runs
the same shared wrapper, and `ai-toolbox mcp` even routes a bare `${VAR}`-in-args server
through it (Codex doesn't interpolate config strings, so the wrapper expands them at
launch). But Codex has **no `headersHelper`**:
a remote server's token maps to `bearer_token_env_var`, which reads the token from the
environment you launch `codex` from - so for a remote MCP on Codex, **export the token**
(it won't be read from the repo `.env`). A `${VAR}` stdio env secret maps to
`env_vars = ["VAR"]`, the same host-env passthrough Claude Code's `${VAR}` already relies on.

**Pi 0.99+ has built-in MCP; the adapter is optional.** `ai-toolbox pi-init` recognises
modern npm-installed Pi and does not install an unnecessary adapter. On older Pi it
installs `pi-mcp-adapter` as before. An active adapter replaces native session MCP;
`ai-toolbox mcp <preset...>` targets the detected implementation. CLI and board share
fresh global/project package detection; `extensions: []` disables an adapter package.
Missing installations, filtered/nonstandard registrations and an explicitly disabled
built-in backend require manual verification rather than a guessed fallback. Configuration support
is checked against Pi 1.2.0 and adapter 5.3.0. Reload/restart Pi, trust the project when
asked, and use `/mcp` to check the actual connected session.

Pi **never interpolates `command`/`args`**, which is why every secret-bearing stdio
preset uses `.agents/mcp/with-dotenv.sh`: it loads the repo `.env` and expands `${VAR}`
in the args at launch, so tokens like `FIGMA_API_KEY` / `SUPABASE_ACCESS_TOKEN` stay in
`.env` (no export needed) and the *same* entry works in Claude Code and Codex. For remote
servers Pi runs a header value that starts with `!` as a *command* at connect time and
uses its stdout - so a `headersHelper` preset like `pixellab` gets a Pi-only
definition (`.pi/mcp.json` for native, `.pi/mcp-adapter.json` for the adapter) with
`"Authorization": "!.agents/mcp/dotenv-header.sh --raw PIXELLAB_API_TOKEN"`,
keeping the same repo-`.env` workflow with no bridge process and no token in the config.
That is the one server that needs a Pi-only definition.

**OAuth is clean on Pi:** a remote server with no static credential (the `clickup`,
`figma`, `expo`, and `sentry` presets today, or any remote MCP you add later) needs no
`auth` key at all - the adapter treats an absent one as deferred auto-detected OAuth and
runs the full OAuth2 + PKCE flow in the browser on first connect, storing the token in
the OS credential store so it survives restarts. No `codex mcp login` equivalent to run.

**Exposure is not lifecycle.** New large/unknown adapter catalogues use
`directTools: "search"` on adapter 2.33+, or compatible proxy exposure (`false`) when
its version is older/unknown. Context7 and an existing server named `excel` remain the
small direct set (Excel is not a bundled preset).
Stdio no longer implies a small catalogue. The stdio/remote process-start defaults
remain independent, and reinstalling a preset preserves deliberate exposure, lifecycle,
approval and filter choices, including inherited global settings. A complete native
preset cannot replace an inherited user-level server and shadow its credentials; that
case is refused without writing. Updated transports do not inherit credentials for
another endpoint. Native Pi uses `exposure: "deferred"`, not adapter fields.

### Inspect and optimise MCP exposure

The CLI and project board use the same Rust engine. Inspection is offline: no server
startup, OAuth, secret-command execution or model calls. Reports show the exposure's
winning file, contributing layers, valid cached counts and explicit **unknown** values.
These are configured-file counts **before project trust and runtime/session overrides**,
not a claim that those tools are available to a live or headless session. Unresolved
configuration is explicitly marked partial. `--backend` is inspection-only.
`doctor` includes the MCP report but `doctor --fix` never silently optimises exposure.

```sh
ai-toolbox mcp-report                       # --json; --backend native|adapter
ai-toolbox mcp-optimise preview --keep-direct context7,excel
ai-toolbox mcp-optimise preview --scope worktrees
ai-toolbox projects scan --root ~/src       # explicitly discover/register more projects
ai-toolbox mcp-optimise preview --scope all  # registered projects + Git worktrees, even outside HOME
ai-toolbox mcp-optimise preview --scope machine  # explicitly includes global Pi settings
ai-toolbox mcp-optimise apply <preview-id>
ai-toolbox mcp-optimise rollback <preview-id>
```

Project scopes edit project configuration, never global/imported files. These files
may be Git-tracked; worktree scope can leave a diff in each selected checkout. Global-only
adapter servers are left unchanged with a notice: adding even a partial project entry
changes trust requirements. Use the explicit machine scope for global changes. Mixed-backend
scopes are refused; optimise same-backend projects separately, or configure global
exposure directly in Pi. Context7/Excel and deliberate native per-tool choices remain
unchanged by default. `--keep-direct` retains named servers unchanged; `--keep-tool SERVER:TOOL` retains individual tools
only when valid cached metadata confirms them. The board offers the same choices,
exact changed-field preview, scope selection, apply and rollback. Editing choices
invalidates the displayed preview. Apply uses the retained preview, not a recalculated
request, and rejects changed inputs before writing. A busy Pi session can update cached
metadata and invalidate the preview; preview again rather than applying stale evidence.

Original bytes are retained in `~/.ai-toolbox/mcp-optimisation/` (directory mode 0700,
records mode 0600). Backups can contain credentials: do not commit or share them.
Preview/recovery records are retained until you remove them; review them periodically,
and keep any backup still needed for rollback.
Rollback refuses to overwrite subsequent edits. A failed partial apply reports its
backup and recovery command. Processes are not stopped, servers are not disabled,
and credentials, permission policy, filters and lifecycle are not rewritten. Exposure
changes invalidate adapter server approvals: **reapprove interactively before running
headless/JSON/RPC sessions**, which may block those tools until approved. Reload/restart
Pi after applying. The toolbox never edits approval records or relaxes project trust.

**Conservative offline limits:** native Pi currently has no compatible disk catalogue;
adapter optimisation and cache identity are certified for **5.3.x** only. Other adapter
versions can be inspected, but are not mutated by the optimiser. Expired/private/mismatched metadata,
secret-dependent identity, resource-generated tools and unverified selector aliases
remain unknown. Imported host configurations, ancestor discovery, package/plugin-owned
MCP sources, config/exposure environment overrides and native credential/per-tool
translation that cannot be resolved safely
are explicitly reported as incomplete and block optimisation rather than guessing.
Preset installation also refuses unresolved inherited configuration rather than risk
overwriting a choice from an unknown source. Unrelated hook/skill repairs still work.
Legacy `mcp-servers` maps must be converted explicitly: introducing `mcpServers` would
shadow the entire legacy map, so installation, migration and optimisation refuse it.
Use Pi's `/mcp` for live inspection of these cases. Commented configuration is readable,
but rewriting a commented destination is refused so annotations are not lost.

**Multiple environments.** Add one server entry per env (they differ only by
`--project-ref`; refs aren't secret). A Supabase PAT is account-level, so the same
`SUPABASE_ACCESS_TOKEN` usually works for every project — see
`presets/supabase-multi-env.json`. **Keep prod `--read-only`** — a read-write MCP
against production is the documented exfiltration risk.

## Background automation

The "set it and forget it" layer. Most of this is **built into Claude Code** — the
job here is to point you at it and encode the one rule that keeps it safe.

| Feature | What | Good for |
|---|---|---|
| `/loop [interval] [prompt]` | re-runs a prompt on an interval in-session (7-day auto-expiry). Can call skills: `/loop 20m /babysit-pr 1234`. Bare `/loop` runs a maintenance prompt (customize via `.claude/loop.md`). | poll CI, tend a PR, periodic checks while the terminal is open |
| `/goal <condition>` | keeps working turn-after-turn until a condition holds. **Always cap it:** "… stop after N turns". | "all tests pass and lint clean" |
| Background Bash (Ctrl-B) | move dev servers / builds / watchers off the main thread; completion lands as a notification | long-running processes, no polling |
| GitHub Action (`anthropics/claude-code-action@v1` · `openai/codex-action@v1`) | the battle-tested unattended agent — PR review, `@claude` / `@codex` mentions, scheduled reports, CI autofix | true unattended, runs in CI not your laptop |
| Routines (managed cloud cron) | scheduled agents that run with your laptop closed (min 1h). Research preview — a green run ≠ success. | nightly triage, dependency bumps, docs-drift PRs |

**The one rule: bound the loop.** Every reliable setup engineers against the
runaway-agent failure mode — turn caps (`/goal … stop after N`), `/loop`'s 7-day
expiry, `--max-turns` in CI, and **sandboxing for any
`--dangerously-skip-permissions` run.** Never wire an unbounded auto-fix loop.

What's here: two drop-in capped workflows — `background/claude-github-action.yml`
(`cp` to `<repo>/.github/workflows/claude.yml`, add an `ANTHROPIC_API_KEY` secret) and
`background/codex-github-action.yml` (`openai/codex-action@v1`, bounded by a read-only
sandbox + `drop-sudo`; add an `OPENAI_API_KEY` secret) — install whichever matches your
harness, or both; `background/loop.md.template` (customize what a bare `/loop` does per
repo); and the **`babysit-pr`** skill — a *triaging* PR watcher that assesses each item
as fix/dismiss/escalate rather than blindly auto-applying.

## Examples

Real, source-verified `AGENTS.md` files — proof the format works, and a model to
imitate. Read them for **shape and altitude**, not to copy verbatim.

| Example | Stack | Shows |
|---|---|---|
| `relik-AGENTS.md` | Bun / Go / Expo / Supabase SaaS | hard rules an AI can't guess — RLS on new tables, draft-filtered aggregates, billed-tag guard, never-edit generated types |
| `keepy-uppy-AGENTS.md` | Unity 6 game | game-dev rules — empty-scene/code-gen, asmdef boundaries, Godot-port magic numbers, stubbed Steam |

Match their shape: a tight header (stack + layout + real commands), then a short list
of *only the non-obvious, get-it-wrong-without-being-told* rules — each with the
rule, why it matters, and how it's enforced. If yours grows past ~100 lines, run the
`lint` skill on it.
