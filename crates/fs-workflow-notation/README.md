# fs-workflow-notation

The short TOML form of a flow, read into and written from the plan values (`read_short`, `write_short`). A `with` value that is a
whole reference to the context (`${ ... }`) is scanned by the format package `fs-format-fsw` (`scan_reference`), the typed
`ContextRef` is the core's, and the reader here checks that the step it names is a step of this flow.

The call step as a notation of the one command (`read_call_step`, `CallText`) is not here any more: it is `fs-format-fsw`, and
callers use that package directly.

Prepared with the help of an AI assistant (Claude).
