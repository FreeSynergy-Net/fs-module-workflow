# Runner plan: `fs-workflow-run` (order 1c of CUT-object-layer)

State: interface slice (WR-1c). Traits and types exist, bodies are `todo!()`; the advisors review the traits before any body.

Workflow: `module-extend`. Every slice is at most 60 minutes and has its own branch, CI and advisor rows.

## Traits and what they reuse

| Object | Pattern | Reuses |
|---|---|---|
| `Task` (one object per task key, registered in `TaskRegistry` by `Keyed::key`) | Interpreter | `Registry`, `Keyed` (fs-interfaces), `StepKindWord` (fs-workflow) |
| `CallTarget` (one object per call namespace, in `CallTargets`) | Strategy in a Registry | `Dispatch`, `Applied`, `Refusal`, `Answer` |
| `WorkflowSource` (port: reads workflow records and bindings) | Port | `Workflow`, `KindName`, `CommandWord` |
| `Importer` (port: stores shipped layers, never an own layer) | Template Method over the profile shape | `Workflow`, `Refusal` |
| `Run`, `Answers`, `RunOutcome`, `RunReport`, `StepTrace` | Memento / Result Object | `Budget`, `Trail`, `Applied`, `Pending` |

The caller-link port is `fs_interfaces::object::Dispatch` itself (nothing new). Operators are `CallTarget`s; `Open` is `Waiting`, never yes.

## Trait line of advisor 1 (applied 21.12.2026)

1. Steps stay flat; the importer turns nested `do` / `switch` bodies into step ids DETERMINISTICALLY (same file = same ids), with a test (S3).
2. One `CallTarget` per namespace; the namespaces are data (the keys the composition root registers from the catalog); an unknown namespace fails `TaskRegistry::check`, the run does not start.
3. `switch` reads only an earlier `Answer`; a `ConditionSpec` may come later as an additive variant.
4. `Open` = `RunOutcome::Waiting`, the action is NOT done, the `Pending` reason is kept. Resumable runs: card, bound to object-layer step 5 (persistent runs).
5. Workflow records use the profile shape with OWN WINS over shipped (inherit / own / empty; empty = shipped), the shipped parent refreshed per version; NOT `ProfileSubject::shipped` (that is the permit floor rule). The own layer is written by a person only; runs never write profiles; rights and floors stay in the door.
6. No `Runner::bound`: the workflow name comes from `offers()` (resolved once).

7. (S1b) A decision call must be followed at once by a `switch` with a branch for yes, no AND open (explicit): `TaskRegistry::check` refuses the plan otherwise (`UnknownTask::DecisionNotSwitched` / `DecisionUncovered`); a target says it asks a decision (`CallTarget::asks_decision`). Kit row `check.decision-needs-switch`.

## Slices

- **S1 interpreter, fake link: DONE 21.12.2026** (`call`, `do`, `switch`, `TaskRegistry::check`, `Runner::run_plan`, budget counter `steps`, `Open` -> `Waiting`; kit rows with bodies; the fakes are in `kit::fake`).
- **S2 data workflows and kind fixes: DONE 21.12.2026.** Plan was: the four workflows as data on `Object`; in `commands.toml`: `owned = true` on `steps`, `rights = "owner-only"`, joined sets `records` + `records.trash`, help texts as text-object names, `foreignCount` read-only, `body` reserved; the fields of `steps` for arguments, `do` body, `switch` cases and `then` (`TaskStep::read` reads them); the module-command `CallTarget` (`fs`) that takes the kind from the command's declaration.
- **S3 importer, profile shape, own wins: DONE 21.12.2026 (WR-S3).** `StoreImporter` over the port `LayerStore` (identity from the link; `refuse_profile_write` before any write); `OwnLayer` + `WorkflowRecord::resolve` (own wins, empty = shipped); `ResolvedSource`; `shipped_from_dir` (format package, flat steps); `flatten` ids `parent.child` (path of names, no counters); kit rows `import.*`.
- **S4 host end to end (60 min):** through `fs-kernel-object-host` of C5 (`WorkflowSource` over the host link; the name from `offers()`); proof: create, edit, delete (confirmed), restore of a workflow object.
