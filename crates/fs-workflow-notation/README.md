# fs-workflow-notation

The step of a workflow as a notation of the one command. A call step names `function:version@namespace` (the word, its version and its
module) and gives its arguments in `with`; the reader makes the one `Command` of it, the same bytes as the command line, the markdown
link, the `<fs-object>` and the MCP call.

```toml
call = "sync:1@tasks"

[with]
programs = ["a", "b"]
since = "3"
note = "${ $context.fetch.title }"
```

1. A text is a text, a list of texts is a list (`[]` is the empty list, an empty item is refused), anything else is refused.
2. A text that is a reference to the context (`${ $context.<step>.<field> }`, the whole text) is a reference, never a text; it is
   resolved by the run, in ONE place, when the command is made.
3. The function of the call may be a standard's name (`createItem`, any case): it is the canonical word of the synonym catalog, so the bytes are the same.
4. The call is an act. The word and the module come only from the call text, never from an argument or a reference.

Prepared with the help of an AI assistant (Claude).
