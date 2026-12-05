# Typed Symbolic Code

Typed Symbolic Code (TSC) is a draft programming language. This repo holds
its working-draft specification and a VS Code extension for it. Nothing runs
TSC programs yet.

## Repository layout

| Path | What it is |
| --- | --- |
| `typed_symbolic_code.tsc` | The language specification, one file. Sections 0 to 2 say how the file and the language are written down. Sections 3 to 9 specify the language. Section 10 holds complete example programs, and section 11 lists everything still undecided. |
| `tools/vscode-tsc/` | VS Code extension: syntax highlighting, header folding, whitespace checks with quick fixes, and lints. See [tools/vscode-tsc/README.md](tools/vscode-tsc/README.md). |
| `docs/` | Contributor docs: the area map, open todos, design notes and audits. See [docs/README.md](docs/README.md). |
| `.vscode/settings.json` | Token colours for the extension's type scopes in this workspace. |

For every path and the area of the spec it belongs to, see
**[docs/area-map.md](docs/area-map.md)**.

## Reading the spec

Start at section 0 of `typed_symbolic_code.tsc`. It explains headers and
rule numbers, the grammar notation (`<Value T>`), how examples state their
outcomes (`; returns: 3`), and the `why:` lines that give the reasons for
rules. Then read sections 1 to 9 in order. Each section is one or more
areas in the [area index](docs/README.md#area-index).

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
```

## Contributing

Contributors (people and agents): read [AGENTS.md](AGENTS.md) for the
commit, docs and todo rules.
