# Schema for design notes

The format and rules of design notes on the spec, taken from
`test_stringification.md`. To start new notes, copy the template in §2 into
a new file in `docs/`, replace each `<...>`, and follow the rules in §1.

Contents:

- §1 Rules
- §2 Template

---

## 1. Rules

### 1.1 Order of parts

A notes file has these parts, in this order. A `---` line goes before each
`##` heading except Decisions, which follows the contents list directly.

| Part      | Heading                                     | Holds                                          |
|-----------|---------------------------------------------|------------------------------------------------|
| Opening   | `# <Title>`                                 | the problem, the legend and the contents list  |
| Decisions | `## Decisions`                              | one table row for each settled answer          |
| §1        | `## 1. The model, as decided`               | the current design, without the arguments      |
| §2        | `## 2. Decisions and their reasoning`       | each choice, why, and what was rejected        |
| §3        | `## 3. What changes in the spec`            | the edits the spec needs                       |
| §4        | `## 4. Open questions, most consequential first` | questions, open and since resolved        |
| §5        | `## 5. Constraints on <the thing designed>` | the properties any further design must keep    |
| Notes     | `## Notes`                                  | the dated history of choices                   |

The contents list names §1 to §5 only.

### 1.2 References and marks

- A plain number, such as 4.6.9.7, is a section of the spec,
  `typed_symbolic_code.tsc`.
- A number with §, such as §2.4, is a section of the same notes. A lettered
  item is written §4.1j.
- `[x]` is decided and `[ ]` is open.
- Syntax is hypothetical, and the opening says so.
- A reference supports a claim from inside the sentence or in parentheses
  after it: `and 4.7 a lint`, `(7.5.4)`, `(§4.3)`.
- A name that may change is called a working name, with a reference to the
  question that will settle it.

### 1.3 Writing

- Plain, short sentences that state behaviour. Give each claim its reason.
- Wrap prose within 80 columns. A table row stays on one line.
- Code, names and exact message text go in backticks. A message or a quoted
  rule also goes in double quotes.
- **Bold** marks a term where it is defined, and a rule that must stand out.
- Examples are fenced blocks with no language tag, indented under the item
  they belong to. A `;` comment gives the result.
- Compare with other languages only to explain a choice.

### 1.4 Decisions table

- The line above it is `Settled on <YYYY-MM-DD>. Change them here if the
  plan changes.`
- The columns are `Topic` and `Decision`. A topic may end with its section,
  such as `(§4.3)`.
- A decision is short and concrete, with exact names and signatures, and
  stands without the reasoning. Write `|` inside a cell as `\|`.

### 1.5 §1, the model

- State what is decided as fact. Reasons belong in §2.
- Use a table where several things differ in the same ways.

### 1.6 §2, decisions and their reasoning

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

### 1.7 §3, changes to the spec

- One bullet for each edit, starting with the spec section.
- Quote the old wording and the new where the change is to wording, say which
  open item the spec can close, and end with the reference to the reasons.

### 1.8 §4, open questions

- Rank by how much other design rests on the answer and how costly it would
  be to change later, and say so under the heading.
- One `###` heading for each topic. A topic may open with a sentence on why
  it matters.
- An open question is a `- [ ]` item ending in `?`, or naming what must be
  specified or defined. It may add a likely resolution.
- A resolved question stays where it is. Mark it `- [x]`, rewrite it as the
  answer, and add `Why:`, `Rejected:` and `Cost accepted:` as in §1.6. A
  short answer can point to the section that explains it.
- Related questions under one topic are lettered, each with a bold title:
  `**a. <Title>.**`.
- A follow-up goes indented under the item that raised it.

### 1.9 §5, constraints

- A numbered list. Each item starts with a bold property, then says why it
  is needed or what it requires.
- List exceptions after it, and point to the parts still open.

### 1.10 Notes

- One bullet for each choice, in the order made:
  `<YYYY-MM-DD>, <topic>: considered <options>. Chose <option>: <reason>.`
- Quote the author where the wording of a reason matters.
- A possible later addition may be recorded here too.

---

## 2. Template

````markdown
# <Title>

<The problem, with the spec sections involved.> These notes record <what
they settle>.

A plain number, such as <n.n.n>, is a section of the spec,
`typed_symbolic_code.tsc`. A number with §, such as §2, is a section of
these notes. `[x]` is decided and `[ ]` is open. Syntax is hypothetical.

Contents:

- §1 The model, as decided
- §2 Decisions and their reasoning
- §3 What changes in the spec
- §4 Open questions, most consequential first
- §5 Constraints on <the thing designed>

## Decisions

Settled on <YYYY-MM-DD>. Change them here if the plan changes.

| Topic | Decision |
|-------|----------|
| <Topic> (§<n.n>) | <Decision.> |

---

## 1. The model, as decided

<The design in brief.>

**<Term>** is <definition>.

- <How it behaves.>

---

## 2. Decisions and their reasoning

### 2.1 <Decision, as a statement> (was <old label>)

- [x] <The rule.>
  - Why: <reason>.
  - Why not <option>: <reason>.
  - Cost accepted: <cost>.
  - Rejected: <option> (<reason>); <option> (<reason>).

---

## 3. What changes in the spec

- <n.n.n> "<old wording>" becomes "<new wording>" (§<n.n>).
- <n.n.n> "<open question>" closes: <answer>.
- <n.n.n> gains <addition> (§<n.n>).

---

## 4. Open questions, most consequential first

Ranked by how much other design rests on the answer and how costly it
would be to change later.

### 4.1 <Topic>

<Why it matters.>

- [ ] **a. <Title>.** <Question?>
  - [ ] <Follow-up question?>
- [x] **b. <Title>.** <The answer.>
  - Why: <reason>.
  - Rejected: <option> (<reason>).

### 4.2 <Topic>

- [ ] <Question?> <Likely resolution, if any.>

---

## 5. Constraints on <the thing designed>

<What is still to be designed.> Whatever it becomes, it must be:

1. **<Property>**, or <what goes wrong>.
   - <What this requires.>

<Exceptions.>

The parts still open are in §<n.n>.

---

## Notes

- <YYYY-MM-DD>, <topic>: considered <options>. Chose <option>: <reason>.
````
