# Todo workflow

How multi-step work is tracked, design work included. The list of open
todos is [../TODO.md](../TODO.md). Each todo has one file in this folder
holding its plan, decisions, steps and notes.

## Files

- `docs/TODO.md`: index of open todos, one row each.
- `docs/todo/README.md`: this workflow, and how to write a todo.
- `docs/todo/_template.md`: template for a todo file.
- `docs/todo/<area>-<slug>.md`: one file per todo.

## Naming

`<area>-<slug>.md`, kebab-case. `<area>` is a name from the
[area index](../README.md#area-index). Use `repo` if the todo spans the
whole repo. Example: `traits-default-methods.md`.

## Adding a todo

1. Copy [_template.md](_template.md) to `docs/todo/<area>-<slug>.md` and
   fill it in. Split the work into checkbox steps. Delete the design parts
   if the todo has no design work.
2. Add a row to [../TODO.md](../TODO.md) using the row template there.
   `Added` is today's date (`YYYY-MM-DD`). `Progress` is `0/N`, where N is
   the number of steps.

A todo with open questions is not ready to work on. Settle them first
(`/resolve`, see [AGENTS.md](../../AGENTS.md#todos)), moving each answer
into Decisions.

## Working on a todo

- Tick steps (`- [x]`) in the todo file as they land.
- Update `Progress` in `TODO.md` in the same commit. It is done steps /
  total steps, e.g. `3/7`. It is a rough measure, not an estimate of time.
- Steps can be added, split or removed as the plan changes. Update the
  total when they are.
- A change of plan goes in Decisions, with a dated line in Notes saying
  what changed and why. Dead ends go in Notes too, not in `TODO.md`.
- Commits follow [AGENTS.md](../../AGENTS.md) as usual (area prefix, one
  logical change each).

## Finishing a todo

1. Move its reasoning into the spec: each entry the todo changed gets
   `why:` lines (spec `#reasons`) carrying the reasons from Decisions,
   Reasoning and Notes that a reader of the spec needs.
2. Delete the todo file and remove its row from `TODO.md`, in the same
   commit. Git history keeps the full notes.

Abandoned todos are removed the same way, without step 1. Put the reason in
the commit message.

## Writing a todo

### Parts

A todo has these parts, in this order. The design parts are for a todo
that designs part of the language; leave them out otherwise. Every heading
in a todo is unique, so each has its own anchor.

| Part | Heading | Holds |
| --- | --- | --- |
| Opening | `# <area>-<slug>` | what needs doing and why, the ids of the spec entries involved, and the header block (Area, Added, Progress) |
| Decisions | `## Decisions` | one table row for each settled answer |
| Steps | `## Steps` | checkbox steps, each one commit or a few |
| Files | `## Files` | the paths the todo is expected to touch |
| The model | `## The model` | design only: the current design, without the arguments |
| Reasoning | `## Reasoning` | design only: each choice, why, and what was rejected |
| Spec changes | `## Spec changes` | design only: the edits the spec needs |
| Open questions | `## Open questions` | always there; `None.` when there are none |
| Constraints | `## Constraints` | design only, optional: the properties any further design must keep |
| Notes | `## Notes` | the dated history of choices |

No contents list. A todo may add a part of its own for context the steps
need, such as a table of counts, right after the opening.

### References and marks

- The spec is cited by id, as a code span that holds only the id:
  `` `#lint_commands` `` (`#references`). `check-refs.js` reports an id
  that names nothing. A placeholder is written `` `#<id>` ``, which it
  does not read as a citation.
- A part of the same todo is named by its heading and linked to its
  anchor: `see [the token tree](#the-token-tree)`. Never by a number: a
  number goes stale silently when parts move.
- An open question that is cited elsewhere has a bold lettered title,
  `**b. Nesting.**`, and is cited by its heading and letter:
  `([the token tree, b](#the-token-tree))`.
- `[x]` is decided and `[ ]` is open.
- Syntax in a design todo is hypothetical, and the opening says so.
- A reference supports a claim from inside the sentence or in parentheses
  after it: ``and `#lint_commands` a lint``, ``(`#bounds`)``,
  `([spans](#spans))`.
- A name that may change is called a working name, with a reference to the
  question that will settle it.

### Writing

- Plain, short sentences that state behaviour. Give each claim its reason.
- Wrap prose within 80 columns. A table row stays on one line.
- Code, names and exact message text go in backticks. A message or a
  quoted rule also goes in double quotes.
- **Bold** marks a term where it is defined, and a rule that must stand
  out.
- Examples are fenced blocks with no language tag, indented under the item
  they belong to. A `;` comment gives the result.
- Compare with other languages only to explain a choice.

### Decisions table

- The line above it is `Settled on <YYYY-MM-DD>. Change them here if the
  plan changes.`
- The columns are `Topic` and `Decision`. A topic may end with a link to
  the heading that explains it: `Spans ([why](#tokens-carry-spans))`.
- A decision is short and concrete, with exact names and signatures, and
  stands without the reasoning. Write `|` inside a cell as `\|`.

### The model

- State what is decided as fact. Reasons belong in Reasoning.
- Use a table where several things differ in the same ways.

### Reasoning

- One `###` heading for each decision, worded as a statement. If it had an
  earlier label, add it: `(was 1C)`.
- Each rule of the decision is a `- [x]` item, followed by these indented
  bullets, in this order, where they apply:
  - `Why:` the reason.
  - `Why not <option>:` the case against the obvious alternative.
  - `Cost accepted:` what the choice makes worse.
  - `Rejected:` every other option considered, each with its reason,
    separated by semicolons.
- A decision that replaces an earlier one says what it replaces.

### Spec changes

- One bullet for each edit, starting with the id of the entry or rule it
  changes, or of the entry a new rule goes in.
- Quote the old wording and the new where the change is to wording, say
  which open item the spec can close, and end with a link to the reasons.

### Open questions

- In a design todo, rank them by how much other design rests on the answer
  and how costly it would be to change later, and say so under the
  heading.
- One `###` heading for each topic. A topic may open with a sentence on
  why it matters.
- An open question is a `- [ ]` item ending in `?`, or naming what must be
  specified or defined. It may add a likely resolution (`Leaning: ...`).
- A resolved question leaves this part: its answer becomes a row in
  Decisions, and its reasons go in Reasoning (in a design todo) or a dated
  line in Notes. A question left open on purpose is marked
  `(deferred YYYY-MM-DD)`.
- Related questions under one topic are lettered, each with a bold title:
  `**a. <Title>.**`.
- A follow-up goes indented under the item that raised it.

### Constraints

- A numbered list. Each item starts with a bold property, then says why it
  is needed or what it requires.
- List exceptions after it, and link to the open questions still to
  settle.

### Notes

- One bullet for each choice, in the order made:
  `<YYYY-MM-DD>, <topic>: considered <options>. Chose <option>: <reason>.`
- Quote the author where the wording of a reason matters.
- A possible later addition may be recorded here too.
