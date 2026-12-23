# generics-loosen-generic-functions

Loosen where a generic function may be used without its type arguments. Today it
may only be called, or bound directly by a define, a let or an entry of an impl
or trait. Every other use needs the type arguments that no dependency settles
(`#unsettled_type_parameter`), and a fn literal can't be given any, since they
follow only a name (`#dot_left_side`). Some of what this refuses has only one
sensible meaning. Syntax is hypothetical.

- **Area:** `generics`
- **Added:** 2026-12-22
- **Progress:** 0/5 (keep in sync with the row in [../TODO.md](../TODO.md))

## What is refused today

From the smallest change to the largest. In all of them, `id` is
`{fn [forall T] |x : T -> T| x}`, bound by a define.

| Use | Example | Today |
| --- | --- | --- |
| A block in the callee's place | `({do {fn [forall T] \|x : T -> T\| x}} 1)` | Error: the do is called, not the fn, so nothing settles T |
| An argument that the other arguments would settle | `(map (array 1 2) Option.Some)` | Error: write `Option.Some [i32]` |
| A place with a written type | `(let f : [u8 -> u8] = id)` | Error: the annotation does not settle T (`#settled_by_arguments`) |
| An alias that stays generic | `(let same = id)` | Error: write `id [T]` |
| A parameter of a generic type | `(h id)`, with `h` taking a `[[forall T] T -> T]` | Error: no generic function can be passed (`#open_generic_function_values`) |

## Decisions

None yet.

## Steps

- [ ] Settle the [open questions](#open-questions) with `/resolve`.
- [ ] Write what is decided into the spec: `#unsettled_type_parameter`, and the
      open questions that it closes.
- [ ] Build it in the type pass and in monomorphization, with a test for each
      use that is now fine and for each that is still an error.
- [ ] Update the messages, so that their advice fits what is still refused.
- [ ] Move the reasoning into the spec as `why:` lines, and delete this todo
      with its `docs/TODO.md` row and its row in the roadmap.

## Files

- `spec/generics.tscd`, `spec/expressions.tscd`
- `compiler/check/src/typeck/expr.rs` (`expr`, `open_expr`, `settled`),
  `compiler/check/src/typeck/call.rs` (`value_target`, `apply`),
  `compiler/check/src/mono.rs`
- Tests in `compiler/check/tests/` and `compiler/eval/tests/`

## Open questions

Ranked by how much other design rests on the answer.

### How far to go

- [ ] **a. A parameter of a generic type.** May a generic function be passed
  whole, so that the function receiving it gives the type arguments
  (`#open_generic_function_values`)? It needs a copy of the receiver for each
  function passed, since there are no runtime dictionaries
  (`#monomorphization`). It also has to say whether `(g [u8] 1)` is fine for a
  parameter `g`, and how two such types compare in canonical text.
- [ ] **b. An alias.** Does `(let same = id)` make `same` a generic function
  too, or is it an error until a type argument is given? It is a rule on names,
  with no new kind of value.

### What may settle a type parameter

- [ ] **a. A block in the callee's place.** Do the call's arguments settle the
  type parameters of a fn that a do, an if or a match gives, when that block is
  what is called? Leaning: yes. The arguments are right there, so
  `#settled_by_arguments` still holds, and the call means the same as with the
  call moved into the block, but for the order of evaluation.
  - [ ] With an if or a match, must every branch be generic in the same way, or
    may each settle its own type parameters from the same arguments?
- [ ] **b. The other arguments of a call.** In `(map (array 1 2) Option.Some)`,
  may the array settle the i32, and that settle the T of `Option.Some`? All of
  it is still written in the call.
- [ ] **c. A written type.** May an annotation, a declared parameter type or an
  output settle it? Then a call's types would no longer follow from the call
  alone, which is the reason that `#settled_by_arguments` gives.
  `#open_inference_sugar` asks the same for a call such as `(list)`, so the two
  should get one answer.

## Constraints

Whatever is loosened, it must be:

1. **Only more programs**, or it can't come after 1.0 without an edition.
   - It turns errors into valid programs, and never changes what a valid program
     means.
2. **Monomorphized**, since every use has to lead to a copy that is known at
   compile time (`#monomorphization`).
   - The check of what grows without end (`#no_growing_recursion`) has to see
     the new uses.
3. **Readable at the use**, or the cost named in `#settled_by_arguments` grows:
   a reader finds each type argument from what stands there.

A generic function that a do discards stays an error: nothing is lost by
refusing it.

## Notes

- 2026-12-22, starting point: the owner asked for it while the front end's bugs
  were fixed ([compiler-front-end-bugs](compiler-front-end-bugs.md)). That work
  made the compiler refuse all of these uses as the spec says, where it had
  accepted some of them and could crash. The owner kept that rule for now, and
  wants it loosened later, for example for a block in the callee's place.
