# Changelog

Version = tag.

## Unreleased

- Added (additive; AI-written, Claude Sonnet 5.5, c9; slice 1b for C14's component port): `fs-workflow-client` gets the port `RunWorkflow::run(&Seat, &StartRequest, &RunInput) -> RunReport` (`Done{result, code}` | `Refused{code, params}` | `Waiting{step}`; `choice-needed` and `match-changed` are refusals with params), `RunInput` (named typed values + object references by id), `FakeRunner` with a script, `RunStarter::may_start` (read-only door question, creates no run; the default REFUSES, fail closed), kit rows `kit_run::*` and `tests/run_workflow.rs` (9 rows; mutant: a permissive default is killed). No fs-rpc in any signature; the real adapter is slice 1c.
- Deprecated: `fs_workflow::WorkflowName` and `WORKFLOW_NAME_MAX` (now `fs_kernel_types::WorkflowName`; same type, so dotted names such as `step.land` parse too; the old name stays as a deprecated alias until the next breaking release). The workspace's own code uses `fs_types::WorkflowName` (the same type through the facade). Dependency `fs-kernel-types` 0.1.20 (lock: `fs-types` 0.1.20).
- Changed (behaviour): the accepted workflow names widen: a name may now join its words with `.` as well as `-` (`step.land`, `record.add`); every name the old type accepted still parses, no accepted name is refused. Written with AI help, Claude Sonnet 5.5.
- Slice S4 (host ports): `fs-workflow-host` has no port of its own any more; it depends on `fs-object-host` 0.2.0 from the registry and uses its generic ports `RecordShelf` (read, own layer) and `ShippedShelf` (shipped layer, held only by the install path). A codec maps a `WorkflowRecord` to the two layers (`Fields`) by the field names of the kind sheet (`title`, `summary`, `aliases`, `steps` as the owned list, one text per step; shipped only: `foreign`, `shippedVersion`); `WorkflowShelf` reads records by `WorkflowName`; `LinkStore` writes the own layer, the private install store writes the shipped layer. Behaviour as before (own wins, refresh keeps own). Written with the help of Claude Sonnet 5.5 (Anthropic).
- S4-0 install identity: the port `WriterRole` (`may_refresh_shipped`, `may_write_own`; implemented for the link `Context`: a person both, nobody else either), `LayerStore::writer` (default: the link's own identity; a host overrides it with its install identity), `StoreImporter` asks `may_refresh_shipped`, `OwnLayerWriter` asks `may_write_own`. Kit: fake `InstallerSeat` (opt-in `conformance` only), `MemoryStore::under`, rows `writer.installer-refreshes-shipped-only`, `writer.person-writes-own`, `writer.nobody-else-writes`. Additive; behaviour for a person is unchanged.
- Slice S3: the importer. `StoreImporter` (profile shape: the shipped record is the parent, refreshed when the shipped version or content changes; a person's own layer is never touched; `Imported::{Added, Refreshed, Unchanged}`), `OwnLayer` / `WorkflowRecord::resolve` (OWN WINS over shipped per field; empty = back to shipped; `foreignCount` and `body` stay the shipped ones), the port `LayerStore` (identity from the link, every write asks `refuse_profile_write`: a run, bot or AI seat is refused), `OwnLayerWriter`, `ResolvedSource`, `shipped_from_dir`. Format package: `flatten`, `Walker::walk_flat`, `import_dir_flat` make nested `do` bodies flat steps with deterministic ids (`parent.child`, sibling `then` and `switch` tests rewritten). `ShippedLayer.version` is now `Option<ShippedVersion>`. Kit rows `import.keeps-own-layer` (body), `import.unchanged-is-unchanged`, `import.empty-own-is-shipped`, `import.keeps-foreign-and-body`, `import.refuses-a-run`; fake `MemoryStore`.
- Slice S2: `TaskStep::read` reads arguments, `do` members, `switch` cases and `then` from the foreign data of a step (the standard crate `fs-workflow` is unchanged; a part outside the closed shapes is refused as `UnknownTask::BadPart`); call targets `CommandTarget` (module command over the caller's link, kind and activity from the command's declaration) and `OperatorTarget` (asks a decision) for the namespaces of `data/call-namespaces.txt` (`fs`, `forms`, `notification`, `operator`); the four action workflows as data files in `workflows/` (bound on `Object`); `ActionBinding::read`. Kind fixes in `commands.toml`: `rights = "owner-only"`, the field `steps` is `owned`, joined sets `records` + `records.trash`, help texts are text-object names; `catalog/commands.json` regenerated (still version 0.0.3: the bump comes with the release). Written with the help of Claude Sonnet 5.5 (Anthropic).
- Slice WR-1c: the interface crate `fs-workflow-run` (traits `Task`, `CallTarget`, `WorkflowSource`, `Importer`; registries; result objects) with `todo!()` bodies for the trait review; plan in `docs/RUNNER-PLAN.md`. Written with the help of Claude Sonnet 5.5 (Anthropic).
- Slice S1: the interpreter for `call`, `do`, `switch` over any `Dispatch`, `TaskRegistry::check`, `Runner::run_plan`, `Open` waits; the conformance kit with fakes.

## 0.0.3 - 20.12.2026

Working version, only lightly tested, may change. Read only; not yet tried in a window.

0.0.2 was tagged but its release run failed (catalog/commands.json not regenerated): first released version is 0.0.3.

- `catalog/commands.json` regenerated with `fs-blueprint commands` for the new version (no code change against 0.0.2).

## 0.0.2 - 20.12.2026

Working version, only lightly tested, may change. Read only; not yet tried in a window.

- The default flows folder is no longer the Unix path in the data: `data/default-sources.txt` now names the folder BELOW the system share place (`workflows`), and the place comes from `fs-trusted-path` (`system_share_dir`, the one place table of the system): Unix `/usr/share/freesynergy/workflows`, Windows `<ProgramFiles>\FreeSynergy\workflows` (where the flow-files set installs them). Before this the service on Windows looked for a Unix path and the list stayed empty. Where the system tells no place the list is empty (nothing is read from the working folder). `--sources DIR` is unchanged.
- New dependency `fs-trusted-path` 0.9 (registry).

## 0.0.1 - 19.12.2026

Working version, only lightly tested, may change. Read only (the commands `workflow.list` and `workflow.get`); not yet tried in a window.

- Port to the released line: the dev-only `[patch.freesynergy]` block is gone; `fs-interfaces` / `fs-module` 0.7, `fs-rpc`, the rights, the service kit and shell 0.9.2 from the registry. CI callers pinned to fs-tool-release 55aca0ac (signature purpose `package`).
- The flow files are NOT part of this package: the service reads `/usr/share/freesynergy/workflows` (setting `workflow.sources`), which is empty until a flow-files package is installed; then the list is empty and the service says so.
- Known limits (cards in CHECKLIST.md): about 55 tasks use the off-spec spelling `run.input` and 4 files are off-spec (they are listed with a foreign part, nothing is lost); no search, no editing, no run view; nested tasks stay inside their top-level step; the files are read once at start.

- New repo skeleton (standard files, CI callers pinned to fs-tool-release 55aca0ac).
- New crate `fs-workflow` (kinds and value objects, no IO): `Workflow`, `Step`, `Foreign`, `Shown`, `Body` (reserved), `WorkflowName`, `StepId`, `StepKindWord`, `StepActor`, `ActorType`, `GateName`, `CallRef`, `ForeignReason`.
- `commands.toml` with the kinds `workflows` and `steps` (both `extends = ["Object"]`, set `records.read`); `catalog/commands.json` generated by `fs-blueprint commands`; words in `texts/en.mf2` and `texts/de.mf2`.
- Dev only: `[patch.freesynergy]` pins the heads of fs-kernel-interfaces and fs-kernel-rpc `next/0.7.0` by git `rev`.
- New crate `fs-workflow-import-swf`: format package `SwfYaml` (`fs_interfaces::object::Format`, reads Serverless Workflow YAML into `workflows`/`steps`), thin `serde_norway` walker that loses nothing (every step keeps its raw YAML and its expressions as foreign parts, the leading comment block too), `swf-core =1.0.0-alpha14` only as the check (its rejections and dropped keys become report lines), alias table, `import_dir` and `ImportReport`.
- Tag gates T1/T2: the alias table is read through the same bounded reader as the flow files (regular file only, size limit; a refusal is a `report.failed` line and the import goes on without aliases); on Unix the reader opens with `O_NOFOLLOW | O_NONBLOCK` (`libc`, Unix only) so a file swapped for a FIFO cannot block the open.
- New crate `fs-workflow-service`: the module as a service (shell `serve` with `ServiceStart`), kinds `workflows` and `steps` read only through the form source: `rows@1.1.0` (search leaf `workflow.name`), `single-record@1.3.0`, `cards-in-columns@1.4.0` with the columns person, AI, machine and other (a step with no known actor is never dropped). Words `--sources DIR`, `--sample`, `--help`; owner only; generated catalog files (`forms.json`, `settings.toml`, `types.bin`), words `step.column.*` in en and de; conformance suite `module_v1` and a client test over the real socket.
- `Shown::text` in `fs-workflow`; the `[patch.freesynergy]` block also covers fs-rpc, the rights, the service kit and shell, fs-module and fs-fixture-kit (dev only).
- The real read commands `workflow.list` and `workflow.get` (access read, activity View, object `Workflow`), answered by the door through the existing forms (rows / single-record): no handler and no second read path; the service starts through `DoorStart` (`door`, `read_forms`) so the door knows the read words. Words en/de. The keys are not yet on `capabilities.txt` of fs-interfaces (CHECKLIST).
- The folder reader takes only regular files of at most 4 MiB (`FILE_LIMIT_BYTES`); a link, pipe, device or larger file is listed in `report.failed` and the rest is imported.
