# TODO

Open multi-step work. One row per todo; details live in its file under
[todo/](todo/). How to add, update and close todos:
[todo/README.md](todo/README.md).

Progress = done steps / total steps in the todo file (rough).

| Todo | Added | Progress | File |
| --- | --- | --- | --- |
| Design the tokens a macro reads and returns | 2026-12-03 | 0/3 | [todo/macros-macro-tokens.md](todo/macros-macro-tokens.md) |
| Design what a macro may run and when it runs | 2026-12-06 | 0/3 | [todo/macros-definition-expansion.md](todo/macros-definition-expansion.md) |
| Lift module structure restrictions (sibling imports, file beside directory, ...) | 2026-12-06 | 0/4 | [todo/programs-module-structure.md](todo/programs-module-structure.md) |
| Generate the prelude's regular impl lists with a script | 2026-12-11 | 0/5 | [todo/builtins-prelude-generator.md](todo/builtins-prelude-generator.md) |
| Design the memory lints (missed_reuse, large_copy) and in-place inline copies | 2026-12-11 | 0/10 | [todo/lints-memory-lints.md](todo/lints-memory-lints.md) |
| Fix the bugs in the front end that were found while fixing older ones | 2026-12-22 | 38/39 | [todo/compiler-front-end-bugs.md](todo/compiler-front-end-bugs.md) |
| Make impl lookup fast where it proves the same goal again and again | 2026-12-22 | 0/6 | [todo/compiler-slow-lookups.md](todo/compiler-slow-lookups.md) |
| Design where a generic function may be used without its type arguments | 2026-12-22 | 0/5 | [todo/generics-loosen-generic-functions.md](todo/generics-loosen-generic-functions.md) |
| Show the module of a type from another module in every message | 2026-12-23 | 0/4 | [todo/compiler-module-names-in-messages.md](todo/compiler-module-names-in-messages.md) |

<!--
Row template (copy below the header row):
| <one-line summary> | YYYY-MM-DD | 0/N | [todo/<area>-<slug>.md](todo/<area>-<slug>.md) |
-->
