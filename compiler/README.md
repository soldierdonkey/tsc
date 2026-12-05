# compiler

The TSC toolchain, written in Rust as a cargo workspace. For now it holds a
provisional interpreter, which runs TSC programs until the compiler can.
The plan is in
[docs/todo/programs-provisional-interpreter.md](../docs/todo/programs-provisional-interpreter.md).

## Crates

| Crate | What it holds |
| --- | --- |
| `syntax/` | The lexer, the parser and project loading (`#lexical`, `#grammar`, `#file_is_module`). |
| `check/` | Name resolution, the dependency pass (`#define_dependencies`), the type pass (`#settled_by_arguments`), monomorphization (`#monomorphization`) and the typed IR. `check::check` runs them all on a loaded project. |
| `eval/` | The evaluator. It reads only the typed IR from `check`. |
| `tsc/` | The `tsc` binary: `tsc run <project>` and `tsc test <project>`, and later `tsc build`. |

`syntax` and `check` are the compiler's own front end and are kept. `eval`
is provisional: it is deleted when the interpreter is retired, once the
compiler runs the example programs.

The crates use only `std`. A commit that adds a dependency says why.

## Building and testing

Needs stable Rust (edition 2024). From this folder:

```sh
cargo build
cargo test
```

Run `cargo test` after every change here, and say so in the commit body
([AGENTS.md](../AGENTS.md)).
