# Common programming tropes: signals, consequences and exceptions

Use this catalogue as a set of questions. It is intentionally broad, not exhaustive. A recognisable pattern is a lead; the changed code and its context must establish whether it is a problem.

## 1. Concrete-type checks instead of a contract

**Signals:** `instanceof`, `get_class`, class-name comparisons, reflection or method/property-existence checks deciding business behaviour; repeated switches on the same concrete types; casts after accepting an overly broad parameter.

**Investigate:** Does the caller already know the type? Is the declared type unnecessarily broad? Does an existing interface, capability method or authoritative field express the actual decision? Do supported implementations get silently excluded? Is this an open hierarchy or a deliberately closed set of variants?

**Prefer, when justified:** a narrower parameter type; the existing contract's behaviour/data; moving the decision to its current owner; an exhaustive match over a closed union. Introduce polymorphism only when it genuinely consolidates existing behaviour or supports actual implementations.

**Legitimate cases:** narrowing unknown input at a boundary, exception classification, framework dispatch, third-party adapters, closed-union discrimination. Runtime checks and static checks solve different problems. In JavaScript, investigate cross-realm/prototype or JSON hydration issues only if this call path actually encounters them.

### The motivating example

```php
attachments: $message instanceof UserMessage
```

This line alone is not enough to call a bug. Read the receiving parameter's definition and the message hierarchy. Find out what `attachments` actually controls; do not assume the name means either permission or attachment presence.

If the decision is whether attachments exist and every supported message exposes `attachments()`, the concrete-class predicate may be the wrong source of truth. If it is a deliberate user-message-only policy in an adapter, the check may be appropriate. If the input is already guaranteed to be `UserMessage`, the predicate may simply be redundant.

A useful comment establishes the mismatch: “`ImportedMessage` also implements the existing attachment contract, but this class check disables its attachments. Can we derive the flag from that contract and cover both implementations?” Only say this after verifying that type, contract and requirement exist. Do not invent `supportsAttachments()` as if it were already an API.

An unhelpful comment is: “Runtime checks are more prone to failure; use an interface.” Moving the same check behind an interface or a renamed helper does not itself resolve the design issue.

## 2. Weak types and invalid states

**Signals:** `any`/`mixed` leaking through typed internals, unchecked assertions, non-null assertions, ignored analysis errors, strings representing several concepts, loosely shaped associative arrays, nullable fields that are always required together, ambiguous booleans and boolean combinations that permit impossible states.

**Look for:** lost guarantees, unit/ID confusion, callers constructing unsupported combinations, sentinel values conflating missing/zero/empty, truthiness dropping valid `0` or `false`, incomplete enum/union handling and default branches hiding new variants.

**Small fix:** preserve inferred types, validate at entry, narrow the real contract, use a discriminated union/enum/value object where it prevents an evidenced invalid state. Keep a boolean for a genuine binary choice; do not wrap every primitive.

## 3. Defensive code hiding a broken invariant

**Signals:** repeated validation deep in trusted code, optional chaining everywhere, silent empty-array/default fallbacks, coercion or clamping that turns bad input into plausible output.

**Look for:** a broken invariant being hidden rather than surfaced, or the same validation diverging across callers. Identify who owns the guarantee before removing any check.

**Small fix:** establish the invariant once at the correct boundary; return a meaningful error where it cannot hold. Preserve checks where input is genuinely optional, stale, concurrent or untrusted. Nullable database data and network data are not safe merely because the source is “internal”.

## 4. Misplaced responsibility and coupling

**Signals:** god objects, feature envy, long chains of collaborator access, leaking storage/transport details, domain logic in UI/controllers, callers needing a concrete subclass, service locators/global mutable dependencies, hidden I/O in constructors/getters.

**Look for:** one rule scattered across layers, an operation requiring knowledge of another object's internals, unexpected side effects, or tests unable to isolate an actual dependency.

**Small fix:** move the rule to its established owner, use the existing boundary or inject the actual dependency. Framework facades and conventional model access are not automatically violations. Do not build a repository/service layer solely to satisfy a slogan.

## 5. Fragile inheritance and broken substitutability

**Signals:** subclasses throwing “not supported” for promised operations, strengthened preconditions, surprising return values, parent methods depending on subclass internals, inheritance used only for incidental code reuse.

**Look for:** a valid base-type caller failing for an existing subtype, or changes to one subtype forcing unrelated siblings to change.

**Small fix:** correct the contract or isolate the genuine capability; use composition where it removes the specific coupling. Inheritance is fine when the behavioural contract holds; replacing it wholesale is not a review fix.

## 6. Duplication versus premature abstraction

**Signals:** repeated business predicates/constants/transforms, shotgun changes for one rule, almost-identical helpers drifting; conversely, one-use factories, generic frameworks, configuration knobs without consumers and abstractions full of caller-specific flags.

**Look for:** duplication of knowledge, not merely similar syntax. Check whether apparently similar cases are required to evolve together or independently.

**Small fix:** centralise the shared decision at its natural owner, or inline a speculative abstraction. Apply DRY, KISS and YAGNI together. Three occurrences is not a magic threshold and one use does not automatically make an abstraction wrong.

## 7. Control-flow and API complexity

**Signals:** deep nesting, repeated branches, flag arguments changing an operation's meaning, long positional parameter lists, output parameters, hidden mutation, temporal coupling (“call A before B”), command/query mixing.

**Look for:** a missed path, invalid ordering, ambiguous call sites or callers unable to tell whether state changes. Length and cyclomatic complexity are clues, not verdicts.

**Small fix:** guard clauses, a named existing operation, an explicit state transition or a cohesive parameter object. Do not split a cohesive function into tiny helpers that only make navigation harder.

## 8. Error handling and observability

**Signals:** swallowed exceptions, broad catches returning success/empty results, catch-and-rethrow without purpose, lost exception causes, inconsistent null/error/result conventions, duplicate logging, sensitive data in logs, unlimited retries.

**Look for:** failures hidden from callers, cleanup skipped, actionable context lost, retrying permanent errors or duplicating irreversible work.

**Small fix:** catch only what can be handled, preserve causal context, report failure through the established contract and use bounded retries for transient failures. A broad catch at a worker/request boundary can be correct when it reliably reports failure and performs cleanup.

## 9. Async, concurrency and side effects

**Signals:** unawaited promises/tasks, async callbacks in non-awaiting iteration helpers, overlapping writes, stale closures, missing cancellation/cleanup, shared mutable state, read-then-write races, jobs dispatched before commit, non-idempotent retries.

**Look for:** early success responses, unhandled rejection, stale overwrites, double charges/messages, lost updates or a worker reading uncommitted data. Trace actual scheduling and transaction boundaries.

**Small fix:** explicit ownership/awaiting, bounded concurrency, atomic operations or appropriate locking, existing after-commit hooks and idempotency where needed. Sequential work may be intentional; maximum parallelism is not inherently better.

## 10. State ownership and UI lifecycle

**Signals:** duplicated derived state, props copied into state without a reset rule, effects calculating values that can be computed during render, effects used for user actions, unstable identity/keys, mutating shared objects, multiple caches claiming ownership.

**Look for:** a concrete drift/reset/race scenario, stale data submitted, unexpected remounts, missing effect dependencies or resource cleanup.

**Small fix:** one source of truth, derive values where appropriate, handle actions at their event boundary and make lifecycle ownership explicit. Local drafts and deliberate optimistic updates are valid when reconciliation is defined. Do not recommend memoisation without an identity or measured cost reason.

## 11. Data integrity and semantic edge cases

**Signals:** floating-point money, implicit units, ad hoc date/time-zone handling, ambiguous inclusive/exclusive boundaries, inconsistent rounding, partial multi-write operations, check-then-insert uniqueness, unsafe schema changes.

**Look for:** specific amounts/dates/edge inputs producing wrong results, violated invariants or deploy compatibility problems. Trace storage and external contracts before changing representations.

**Small fix:** the established money/date representation and rounding policy, explicit boundary semantics, database constraints/transactions and compatible migration sequencing. Avoid proposing sweeping data migrations for a local issue.

## 12. Performance and resource use

**Signals:** N+1 queries, I/O in loops, eager loading whole datasets, missing pagination/bounds, repeated expensive computation, accidental quadratic traversal, leaked handles/listeners/timers, caches without invalidation or limits.

**Look for:** concrete query counts, input sizes, request amplification or lifecycle leaks. “This looks slow” is not evidence. Consider consistency costs of caching and semantic differences of bulk operations.

**Small fix:** existing bulk/eager APIs, bounded iteration, appropriate cleanup and only necessary caching. Preserve authorised scopes and domain hooks when suggesting bulk operations. Do not trade away clarity for unmeasured micro-optimisation.

## 13. Trust boundaries and security

**Signals:** UI-only authorisation, missing tenant/ownership scopes, unsafe SQL/shell/HTML construction, mass assignment, SSRF-capable URLs, path traversal, insecure secret handling, trusting deserialised data or client-provided privilege/state.

**Look for:** a reachable input-to-sink path and the actual sanitisation/authorisation guarantees. Validation is not authorisation; authentication is not ownership. Existing frameworks may already supply protection, so inspect them.

**Small fix:** enforce policy server-side at the correct boundary, parameterise/encode for the destination and use approved APIs. Never remove a security check merely because another layer usually filters the input.

## 14. Tests that do not prove behaviour

**Signals:** only happy paths, implementation-detail mocks, mocks that bypass the changed behaviour, snapshots masking important assertions, nondeterministic clocks/randomness/sleeps, assertions copied from the implementation, disabled tests or loosened expectations.

**Look for:** a regression the new test would still pass, important variants missing, retries/failure behaviour untested or fixtures violating production contracts.

**Small fix:** name the observable behaviour and the smallest regression case, including a relevant failure/edge case. A bug-fix test should fail for the original defect. Do not demand tests of private methods, universal integration tests or arbitrary coverage percentages.

## 15. Compatibility and change hygiene

**Signals:** renamed public fields/enum values without migration, changed null/error semantics, serialised class names, removed APIs with live consumers, hand-edited generated code, dependencies added for trivial work, unrelated refactors in a fix.

**Look for:** actual consumers, persisted records, deploy ordering, existing generated-file workflows and dependency/security/maintenance cost. Verify library versions before recommending APIs.

**Small fix:** preserve or deliberately migrate the contract, update the source and regenerate, or reduce scope. Name the affected consumer rather than merely alleging a breaking change.

## 16. Naming and intent

**Signals:** misleading names/units, magic values encoding business rules, stale comments, names that hide side effects or invert a predicate, inconsistent vocabulary for the same domain concept.

**Look for:** a real misunderstanding at a call site or duplicated unexplained business knowledge. Check established terminology and any external format constraints.

**Small fix:** a precise name or existing named constant/type. Respect the repository's documentation policy. Personal preferences over spelling, brace style or method order are not substantive findings.
