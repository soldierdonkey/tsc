// Run: node test/refs.test.js
"use strict";
const assert = require("assert");
const { scan, checkRefs, definitionText, fileKind, isName, renameIds } = require("../refs");

const SPEC = [
  ";;;; lexical rules #lexical",
  "",
  ";;; comments #comments",
  "; - #comment_start A comment starts with ; and runs to the end of the line",
  ";   (#doc_comments).",
  ";   - a nested item",
  "; - an uncited rule",
  "",
  "(+ 1 2)  ; a comment after code  [#comment_start]",
  "",
  ";;; doc comments #doc_comments (todo)",
  "; - #doc_target A doc comment attaches to the item below it (#comments,",
  ";   #comment_start).",
  '(print "#not_a_ref ; nor this")  ; but #comment_start is',
  ";: a doc citing (#doc_target)",
].join("\n");

const ids = (list) => list.map((x) => x.id);
const at = (text, x) => text.slice(x.start, x.end);

let failed = 0, count = 0;
const check = (name, fn) => {
  count++;
  try {
    fn();
  } catch (e) {
    failed++;
    console.log(`FAIL ${name}\n${e.message}\n`);
  }
};

check("file kinds", () => {
  assert.deepStrictEqual(["a.tscd", "b/c.tsc", "d.md", "e.js"].map(fileKind), ["tscd", "tsc", "markdown", null]);
});

check("names are snake_case", () => {
  assert.deepStrictEqual(["option_result", "a1", "Option", "_x", "x-y", ""].map(isName), [true, true, false, false, false, false]);
});

check("definitions: headers, (todo) headers and rule bullets", () => {
  const { defs } = scan(SPEC, "tscd");
  assert.deepStrictEqual(ids(defs), ["lexical", "comments", "comment_start", "doc_comments", "doc_target"]);
  assert.deepStrictEqual(defs.map((d) => d.kind), ["header", "header", "rule", "header", "rule"]);
  for (const d of defs) assert.strictEqual(at(SPEC, d), "#" + d.id);
});

check("references: in parentheses, tags, docs and trailing comments, not strings", () => {
  const { refs } = scan(SPEC, "tscd");
  assert.deepStrictEqual(ids(refs), ["doc_comments", "comment_start", "comments", "comment_start", "comment_start", "doc_target"]);
  for (const r of refs) assert.strictEqual(at(SPEC, r), "#" + r.id);
});

check("a header id is the last word; one earlier in the title is a reference", () => {
  const { defs, refs } = scan(";;; about #lexical rules #rules", "tscd");
  assert.deepStrictEqual([ids(defs), ids(refs)], [["rules"], ["lexical"]]);
});

check("a header without an id defines nothing", () => {
  assert.deepStrictEqual(scan(";;; 1.2 tokens and whitespace\n; 1. a rule", "tsc"), { defs: [], refs: [] });
});

check(";;: and ;;! are not headers", () => {
  const { defs, refs } = scan(";;: ordinary #a\n;;! ordinary #b", "tsc");
  assert.deepStrictEqual([ids(defs), ids(refs)], [[], ["a", "b"]]);
});

check("a rule id must come first on the bullet", () => {
  const { defs, refs } = scan("; - The rule (#other)\n;   - #nested a nested bullet", "tscd");
  assert.deepStrictEqual([ids(defs), ids(refs)], [["nested"], ["other"]]);
});

check("not ids: #Name, a#b, ##x, &#x", () => {
  assert.deepStrictEqual(scan("; #Name a#b ##x &#38 (#ok)", "tsc").refs.map((r) => r.id), ["ok"]);
});

check("char literals do not open a string", () => {
  assert.deepStrictEqual(ids(scan("(list ';' '\\'')  ; (#x)", "tsc").refs), ["x"]);
});

check("markdown: only a code span holding just the id, outside fences", () => {
  const md = "See `#comments` and `#a, #b`, `(#c)`, #d.\n```\n`#e`\n```\n`#f`";
  const { refs } = scan(md, "markdown");
  assert.deepStrictEqual(ids(refs), ["comments", "f"]);
  for (const r of refs) assert.strictEqual(at(md, r), "#" + r.id);
});

check("checkRefs reports unknown and duplicate ids", () => {
  const issues = checkRefs([
    { path: "spec/a.tscd", text: SPEC },
    { path: "spec/b.tscd", text: ";;; again #comments\n; see (#missing)" },
    { path: "docs/x.md", text: "`#doc_target` and `#gone`" },
    { path: "notes.txt", text: "; (#ignored)" },
  ]);
  assert.deepStrictEqual(
    issues.map((i) => [i.path, i.id, i.message.split(" ").slice(1, 3).join(" ")]),
    [
      ["docs/x.md", "gone", "names no"],
      ["spec/a.tscd", "comments", "is defined"],
      ["spec/b.tscd", "comments", "is defined"],
      ["spec/b.tscd", "missing", "names no"],
    ]
  );
  assert.match(issues[1].message, /also spec\/b\.tscd:1/);
});

check("checkRefs is quiet on a consistent spec", () => {
  assert.deepStrictEqual(checkRefs([{ path: "a.tscd", text: SPEC }]), []);
});

check("definitionText: a rule and its continuation lines", () => {
  const def = scan(SPEC, "tscd").defs.find((d) => d.id === "comment_start");
  assert.strictEqual(definitionText(SPEC, def), SPEC.split("\n").slice(3, 6).join("\n"));
});

check("definitionText: a header up to the next header", () => {
  const def = scan(SPEC, "tscd").defs.find((d) => d.id === "comments");
  assert.strictEqual(definitionText(SPEC, def), SPEC.split("\n").slice(2, 9).join("\n"));
});

const FILES = [
  { path: "spec/a.tscd", text: SPEC },
  { path: "docs/x.md", text: "See `#comment_start`, not #comment_start or `#comments_x`." },
  { path: "notes.txt", text: "; (#comment_start)" },
];

check("renameIds renames definitions and citations everywhere", () => {
  const { errors, changed } = renameIds(FILES, new Map([["comment_start", "comment_begin"]]));
  assert.deepStrictEqual(errors, []);
  assert.deepStrictEqual(changed.map((c) => [c.path, c.count]), [["spec/a.tscd", 4], ["docs/x.md", 1]]);
  assert.strictEqual(changed[1].text, "See `#comment_begin`, not #comment_start or `#comments_x`.");
  assert.ok(!changed[0].text.includes("comment_start"));
  assert.deepStrictEqual(checkRefs([{ path: "a.tscd", text: changed[0].text }]), []);
});

check("renameIds swaps at once", () => {
  const { errors, changed } = renameIds(FILES.slice(0, 1), new Map([["comments", "doc_comments"], ["doc_comments", "comments"]]));
  assert.deepStrictEqual(errors, []);
  const { defs } = scan(changed[0].text, "tscd");
  assert.deepStrictEqual(defs.map((d) => d.id), ["lexical", "doc_comments", "comment_start", "comments", "doc_target"]);
});

check("renameIds refuses bad names, unknown ids and collisions, changing nothing", () => {
  const { errors, changed } = renameIds(FILES, new Map([["nope", "fine"], ["comments", "Bad"], ["doc_target", "lexical"], ["comment_start", "x"], ["doc_comments", "x"]]));
  assert.deepStrictEqual(errors, [
    "#nope is not defined",
    "#Bad is not snake_case",
    "#lexical is already defined, and #doc_target would become it",
    "#comment_start and #doc_comments would both become #x",
  ]);
  assert.deepStrictEqual(changed, []);
});

console.log(failed ? `${failed} failed` : `all ${count} passed`);
process.exit(failed ? 1 : 0);
