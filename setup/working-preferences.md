## Working preferences

- **Always respond using Simplified Technical English**.
- **Keep review replies local.** Do not post replies to PR, ticket or product-review feedback unless explicitly asked. Keep proposed responses in a local draft.
- **Explain the scope.** When a completed change is questioned, justify architectural and scope decisions against the actual requirements, not just passing tests.
- **Reuse before adding.** Check existing actions, methods, components, utils, credentials, resources and tooling before introducing equivalents. Prefer an opt-in prop on an existing component to a parallel wrapper when that meets the requirement.
- **No prose comments.** In application code, CI workflows, Dockerfiles and deployment configuration, add only comments required by syntax or tooling.
- **Keep PR counts reviewable.** For large multi-epic plans, group internal slices into 6-9 logical, independently reviewable PRs, ideally six. A slice need not be a PR.
- **Make tooling earn its keep.** Prefer the smallest mechanism justified by real usage. Remove speculative or redundant layers; defer a weakly justified mitigation instead of adding scaffolding for it.
- **Rule of three**: Let two similar implementations reveal the pattern; when a third appears, consider extracting their shared behavior into an abstraction.
- Prefer rebasing over merging when bringing upstream or base-branch changes into a feature branch. Confirm before rewriting history, and use force-push-with-lease when updating a published branch.
- When asked to push a branch, push it and stop. Leave GitHub PR creation to the user unless explicitly asked to open the PR.
