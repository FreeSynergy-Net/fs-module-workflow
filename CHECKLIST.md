# Checklist of fs-module-workflow

What is left to complete THIS repo (see the rules of the central checklist; an item that changes two or more repos stays there).

## Open

- [ ] WO-3: crate `fs-workflow-import-swf`: thin walker over `serde_norway` (every step keeps its raw subtree as one `Foreign`), `impl Format for SwfYaml`, aliases from `workflow-aliases.tsv`, `ImportReport`, three handwritten fixtures; swf-core `=1.0.0-alpha14` only as the check; kit rows 1-5 on the fixtures.
- [ ] WO-4: crate `fs-workflow-service` (copy person's shape: `serve_command`, `--sample`, `--sources DIR`), `ModuleRead` level 1, `catalog/forms.json` (rows, single-record, cards-in-columns), owner-only rules, `fs-module` conformance; add the `semver fs-workflow-service` step to `.github/workflows/semver.yml` (and `fs-workflow-import-swf` with WO-3); first start and first sight together with the program description `fs-workflows`.
- [ ] WO-5: read all 73 flows + `run/rules.yaml` + `chains/*.chain.yaml` through the importer; report and foreign list to the strategy; round trip equal; upstream issue text for swf-core `run.workflow.input` (user step).
- [ ] WO-6: contract read half: `workflows.capnp` read + `workflow.list/get` in `capabilities.txt` (fs-kernel-interfaces, additive after the 0.7.0 tag); packaging lines (Repository `data/rpm-repos.txt`, Catalog `packages.toml`, `workflow.sources` in `catalog/settings.toml`); `release-environment-check` before the first tag.
- [ ] Before any tag: fs-kernel-interfaces and fs-kernel-rpc 0.7.0 are tagged; drop the dev-only `[patch.freesynergy]` block and pin the tags.
- [ ] Gap: the actor "machine" has no released actor-kind key in `fs-actor-kinds` (only `person()`/`ai()`); until it has one `StepActor::Machine` is matched in one place (`step_actor.rs`). Card for fs-actor-kinds (`core.service`?).
- [ ] Reserved: `body` of `Workflow` is empty and never read (OX-2 not designed).
