# Example programs

Each folder holds one complete program, the entry module of its project
in `src/main.tsc`. The tags in its comments, such as `[#closures]`, point
at the spec rules each part relies on.

Each program has a folder of its own because each defines main and is the
entry module of its project (`#main`). The `src/` folder matches the
paths of the spec's own examples, and leaves room for a manifest once the
spec settles how a project's root is found (`#open_project_root`).

Run one, or check its doc examples, with the provisional interpreter
([Running TSC programs](../README.md#running-tsc-programs)):

```sh
tsym run examples/fizzbuzz
tsym test examples/fizzbuzz
```
