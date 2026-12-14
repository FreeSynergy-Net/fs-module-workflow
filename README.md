# fs-module-workflow

FreeSynergy workflow module: workflows and their steps as OBJECTS (kinds `workflows` and `steps`, both extending `Object`), read from Serverless Workflow files. Working version, only lightly tested, may change.

**Status: skeleton.** Only the crate `fs-workflow` (kinds and value objects, no IO) exists. The importer (`fs-workflow-import-swf`) and the service (`fs-workflow-service`) follow, see `CHECKLIST.md`.

## Crates

- `fs-workflow`: the kinds `Workflow` and `Step`, their value objects (`WorkflowName`, `StepId`, `CallRef`, `Foreign` ...). No IO, no service.
- `fs-workflow-import-swf` (later): the format package that reads Serverless Workflow YAML.
- `fs-workflow-service` (later): the module as a service over fs-rpc, with its form source.

## Known limits

- The read slice only reads and shows; nothing is run and no expression is evaluated.
- Rights (later): own user only, as for the person module; no group rights until the group module serves them.
- Developed against fs-kernel-interfaces and fs-kernel-rpc `next/0.7.0` through a dev-only `[patch.freesynergy]` block (see `Cargo.toml`); it goes away when 0.7.0 is tagged.

## About the AI help

This repository is written with the help of Claude (Anthropic), an AI. The commits say so (`Co-Authored-By`). Every change is checked by tests and by a second review before it lands on `main`.

Licence: MIT OR Apache-2.0.
