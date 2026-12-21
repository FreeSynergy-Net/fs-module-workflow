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

## Slices after the trait review

- **S1 interpreter, fake link (60 min):** bodies of `TaskRegistry`, `TaskStep::read`, `Run::begin`, `Runner::run`, `CallTargets::of`; task objects `call`, `do`, `switch` (one file each); a fake `Dispatch` and fake operator; kit rows `task.key-is-standard`, `registry.fails-closed`, `run.open-is-never-yes`, `run.holds-no-rights`. Budget counter `steps` stops a run.
- **S2 data workflows and kind fixes (60 min):** `object.create.direct`, `object.update.direct`, `object.delete.confirmed`, `object.restore.direct` as data on `Object` (`for`, `word`); in `commands.toml`: `owned = true` on `steps`, `rights = "owner-only"` at the top, joined sets `records` + `records.trash` on `workflows`, help texts as text-object names, `foreignCount` read-only, `body` reserved; the fields of `steps` that the runner needs (arguments, `do` body, `switch` cases) replace today's `foreign` parts for the four workflows.
- **S3 importer, profile shape (60 min):** `Importer` over `fs-workflow-import-swf`: shipped record = parent, refreshed per version; own layer = the person's edit; empty = back to shipped; kit row `import.keeps-own-layer`.
- **S4 host end to end (60 min):** the four workflows run through `fs-kernel-object-host` of C5 (`WorkflowSource` over the host link, `Runner::bound`, `Applied` back to the component); proof: create, edit, delete (confirmed), restore of a workflow object.

## Open design questions

See the report of the slice (advisor questions 1-6). Answers are written here before S1 starts.
