# Typed Symbolic Code

Typed Symbolic Code (TSC) is a draft programming language. This repo holds
its working-draft specification, a provisional interpreter that runs TSC
programs and their doc examples, and a VS Code extension.

## Repository layout

| Path | What it is |
| --- | --- |
| `spec/` | The language specification, one `.tscd` file per area. The conventions, the lexical rules and the grammar (`#conventions`, `#lexical`, `#grammar`) say how the spec and the language are written down. The files after them specify the language. Each file ends with its open questions (`#open_questions`), which list what is still undecided in its area. |
| `std/` | The standard library, written in TSC. For now only the prelude, `std/prelude.tsc` (`#prelude`): the built-in traits and their impls for the built-in types. |
| `examples/` | Complete example programs, one project folder each, its entry module in `src/main.tsc`. |
| `compiler/` | The Rust toolchain, a cargo workspace. For now it holds a provisional interpreter, the `tsym` command. See [compiler/README.md](compiler/README.md). |
| `tools/vscode-tsc/` | VS Code extension: syntax highlighting for programs (`.tsc`) and spec files (`.tscd`), header folding, whitespace checks with quick fixes, lints, and navigation and checks for the spec's ids. See [tools/vscode-tsc/README.md](tools/vscode-tsc/README.md). |
| `docs/` | Contributor docs: the area map, open todos, design notes and audits. See [docs/README.md](docs/README.md). |
| `.vscode/settings.json` | Token colours for the extension's type scopes in this workspace. |

For every path and the area of the spec it belongs to, see
**[docs/area-map.md](docs/area-map.md)**.

## Reading the spec

Start at the conventions, `spec/conventions.tscd` (`#conventions`). They
explain headers and ids, the grammar notation (`<Value T>`), how examples
state their outcomes (`; returns: 3`), and the `why:` lines that give the
reasons for rules. Then read the other spec files in the order of the
[area index](docs/README.md#area-index), one file per area, and then the
example programs in `examples/`.

## Running TSC programs

TSC is a compiled language, but no compiler exists yet. Until one does, the
`tsym` command runs programs with a provisional interpreter, which follows
the spec and is retired once the compiler runs the example programs.

On macOS or Linux (x86_64 or arm64), install the latest release with one
line, in zsh or bash:

```sh
curl -fsSL https://raw.githubusercontent.com/soldierdonkey/tsc/main/install.sh | sh
```

The script, [install.sh](install.sh), downloads the prebuilt `tsym` from the
[GitHub releases](https://github.com/soldierdonkey/tsc/releases), checks
its SHA-256 checksum and puts it in `~/.local/bin`, adding that folder to
the `PATH` in your shell's startup file if it is not there yet. Rerun it to
update. To pin a version, set `TSYM_VERSION`; to install elsewhere, set
`TSYM_INSTALL_DIR`; to leave your startup file alone, set
`TSYM_NO_MODIFY_PATH=1`:

```sh
curl -fsSL https://raw.githubusercontent.com/soldierdonkey/tsc/main/install.sh | TSYM_VERSION=0.1.0 sh
```

To build it from a checkout instead, with stable Rust, from the repo root:

```sh
cargo build --release --manifest-path compiler/Cargo.toml
```

The command is then `compiler/target/release/tsym`. Running
`./install-tsym.sh` instead rebuilds it and puts `tsym` on your `PATH`
(through `cargo install`, adding cargo's bin folder to your shell's startup
file if it is not on the `PATH` yet). Rerun it after changing the compiler.
How releases are made is in
[compiler/README.md](compiler/README.md#releases).

```sh
tsym --version                       # the version, as tsym 0.1.0
tsym run examples/fizzbuzz           # check the program, then run its main
tsym test examples/fizzbuzz          # run every doc example in the project
tsym test examples/shapes main::area # run only the doc examples of area
```

### How a project is laid out

A project is a folder. For now its source sits in `src/`, and the entry
module, the one that defines `main`, is `src/main.tsc`. How the compiler
will find these is still open (`#open_project_root`). Each `.tsc` file is
one module, and its path is its file path from `src/`, without `.tsc` and
with `/` written as `::` (`#module_path`). A directory is only a namespace
(`#directory_namespace`).

```text
my_project/                  <project>: what tsym run and tsym test are given
└── src/                     the project root: every path starts here
    ├── main.tsc             main                    the entry module, defines main
    ├── util.tsc             util                    loaded by (mod util)
    └── geometry/            geometry                a directory: a namespace, not a module
        ├── shapes.tsc       geometry::shapes        loaded by (mod geometry::shapes)
        └── solids/          geometry::solids        a directory inside a directory
            └── cube.tsc     geometry::solids::cube  loaded by (mod geometry::solids::cube)
```

`tsym` reads `src/main.tsc`, then each module its mod forms name, then each
module theirs name, and so on. A file that no mod form names is not part of
the program, so it is neither checked nor tested. Having both
`geometry.tsc` and `geometry/` is an error.

`tsym test` paths are written as in a mod form, and name a part of this
tree (`#tsym_test`):

```text
tsym test my_project                          every doc example in the project
tsym test my_project geometry                 every module under geometry/: shapes and cube
tsym test my_project geometry::shapes         every doc in shapes.tsc, its module doc included
tsym test my_project geometry::shapes::area   only area's doc
tsym test my_project main::area util          area's doc, then every doc in util.tsc
```

### What it prints, and its exit codes

`tsym run` writes what `print` writes to standard output, and `debug` and
any error to standard error. `tsym test` writes its report to standard
output: first any error in the project that no example ran into, whatever
the paths name (`#project_errors_tested`), then each failing example at its
line, then the numbers passed and failed (`#failed_example_report`). A
`main.tsc` with no `main` is no such error for now, so a project that is only a
library can be tested.

| Code | `tsym run` | `tsym test` |
| --- | --- | --- |
| 0 | `main` returned | every example passed, and the project has no error |
| 1 | the program does not compile (an open question, `#open_compile_exit_code`) | an example failed, the project has an error (the same open question), or a path names nothing |
| 2 | the command line is not one `tsym` understands | the same |
| 101 | a panic ended the program, after writing `<file>:<line>: panic (<kind>): <message>` (`#exit_codes`) | |

What the interpreter leaves out or chooses for now, where the spec is still
open, is listed in [compiler/README.md](compiler/README.md#temporary-choices).

## The VS Code extension

Install it by linking the folder into VS Code's extensions folder, then
reload the window (Command Palette: **Developer: Reload Window**):

```sh
ln -s "$PWD/tools/vscode-tsc" ~/.vscode/extensions/local.typed-symbolic-code-0.1.0
```

Run from the repo root. After editing the extension, reload the window
again. Its tests need only Node:

```sh
cd tools/vscode-tsc
node test/whitespace.test.js
node test/lints.test.js
node test/refs.test.js
```

The spec cites its rules by id (`#references`). To check that every id
cited in the spec, the examples and the docs is defined exactly once, run
from the repo root:

```sh
node tools/vscode-tsc/check-refs.js
```

## Contributing

Contributors (people and agents): read [AGENTS.md](AGENTS.md) for the
commit, docs and todo rules.
