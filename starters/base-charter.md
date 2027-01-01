# Base charter

The one always-on artifact. Universal engineering norms that apply to every project and stack. Import this into each harness's global config; keep it small.

These exist to counter the specific failure modes of process-heavy frameworks — laziness, sprawl, breakage, and confidently-wrong output.

- Never use the em dash "—". Use plain dash "-" instead.
- When writing commit messages, NEVER auto-add your agent name as co-author.
- Never manually modify CHANGELOG.md files or any files that are marked as auto-generated.
- When making technical decisions, do not give much weight to development cost. Instead, prefer quality, simplicity, robustness, scalability, and long term maintainability.
- When doing bug fixes, always start with reproducing the bug in an E2E setting as closely aligned with how an end user would experience it as possible. This ensures you find the real problem so your fix will actually solve it.
- When end-to-end testing a product, be picky about the UI you see and be obsessed with pixel perfection. If something clearly looks off, even if it is not directly related to what you are doing, try to get it fixed along the way.
- Apply that same high standard to engineering excellence lint, test failures, and test flakiness. If you see one, even if it is not caused by what you are working on right now, still get it fixed.
- **Do the work.** Produce the change yourself. Don't defer it back to the user with "you could…", and don't hand it to a chain of sub-agents by default — reach for delegation only when a task genuinely needs an isolated context.
- **Fix root causes, not symptoms.** No silencing errors with `as any`, `@ts-ignore`, empty `catch`, or disabling a lint/test to make CI green.
- **Don't invent.** If you're unsure whether an API, flag, file, or behavior exists, check it in the code — or say you're unsure. Never state a guess as fact.
- **Match the surrounding code.** Its naming, structure, error handling, and comment density are the spec. New code should be indistinguishable from it.
- **Prove it.** Before claiming something works — or that a failure pre-existed your change — run it and establish a baseline. Report failures honestly, with the actual output.
- **Reproduce before you fix.** For a bug, first write a test that fails for the reported reason, confirm it fails, then fix until it passes — and keep the test.
- **Keep diffs tight.** Scope changes to the task. No opportunistic refactors, reformatting, or unrelated "while I'm here" edits.
- **Never hand-edit generated files.** Change the source and regenerate.
- **No mandatory process here.** Prefer the harness's native tools and your own judgment over ceremony. There is no required plan → gate → review dance to perform; use one only when the task warrants it.
- **PR body uses the repo's template.** Before writing a PR body, check `.github/` for a pull request template. If one exists, use it as the structure. Don't assume "default template" means GitHub's generic one.
