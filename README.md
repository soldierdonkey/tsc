# Typed Symbolic Code

Typed Symbolic Code (TSC) is a draft programming language. This repo holds
its working-draft specification and a VS Code extension for it. Nothing runs
TSC programs yet.

## Repository layout

| Path | What it is |
| --- | --- |
| `spec/` | The language specification, one `.tscd` file per area. The conventions, the lexical rules and the grammar (`#conventions`, `#lexical`, `#grammar`) say how the spec and the language are written down. The files after them specify the language. Each file ends with its open questions (`#open_questions`), which list what is still undecided in its area. |
| `examples/` | Complete example programs, one project folder each, its entry module in `src/main.tsc`. |
| `compiler/` | The Rust toolchain, a cargo workspace. It holds the start of a provisional interpreter, not yet able to run programs. See [compiler/README.md](compiler/README.md). |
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
