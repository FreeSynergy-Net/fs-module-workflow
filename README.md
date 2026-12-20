# fs-module-workflow

FreeSynergy workflow module: workflows and their steps as OBJECTS (kinds `workflows` and `steps`, both extending `Object`), read from Serverless Workflow files. Working version, only lightly tested, may change.

**Status: read-only slice.** The kinds, the importer and the service exist; the service reads the flow files at its start and shows them (list, one workflow, the steps as cards in the columns person, AI, machine and other). Nothing is created, changed, run or triggered. See `CHECKLIST.md`.

## Crates

- `fs-workflow`: the kinds `Workflow` and `Step`, their value objects (`WorkflowName`, `StepId`, `CallRef`, `Foreign` ...). No IO, no service.
- `fs-workflow-import-swf`: the format package that reads Serverless Workflow YAML and loses nothing.
- `fs-workflow-service`: the module as a service over fs-rpc, with its form source (`rows@1.1.0`, `single-record@1.3.0`, `cards-in-columns@1.4.0`) and the two read commands `workflow.list` and `workflow.get`.

## Start

```
fs-workflow-service --sources /srv/FreeSynergy/fs-tool-release/workflows   # the real flow files
fs-workflow-service --sample                                                # three small flows of the package
fs-workflow-service --help
```

Without `--sources` the folder is the shipped default `data/default-sources.txt` (the folder `workflows` below the system share place: `/usr/share/freesynergy/workflows` on Linux, `<ProgramFiles>\FreeSynergy\workflows` on Windows); if it is missing the list is empty and the service says so on stderr.

## Known limits

- The read slice only reads and shows; nothing is run and no expression is evaluated.
- Rights: own user only (`OwnerOnly`, as for the person module); no group rights until the group module serves them.
- The owner is a stand-in id (`data/standin-owner.txt`) until the person module serves on 0.7 (the 0.6 person service cannot be linked into the 0.7 graph); the transport still admits only the OS user of the service.
- The folder of the flow files is read once at start; changing a file needs a restart. The flow files are not shipped by the module package yet (CHECKLIST).
- Built on the released line (fs-interfaces 0.7, fs-rpc 0.9) from the registry `freesynergy`; no patch block.

## About the AI help

This repository is written with the help of Claude (Anthropic), an AI. The commits say so (`Co-Authored-By`). Every change is checked by tests and by a second review before it lands on `main`.

Licence: MIT OR Apache-2.0.
