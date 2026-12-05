// Run: node test/lints.test.js
"use strict";
const assert = require("assert");
const { checkLints } = require("../lints");

const LONG = "count_employees_in_every_department"; // 35 characters
const AT_LIMIT = "a".repeat(30);

// [description, input, expected [{ text, severity }] of the flagged ranges,
//  options (spec: true for a spec document)]
const CASES = [
  ["a name at the limit is fine", `(define ${AT_LIMIT} = 1)`, []],
  ["a name over the limit warns", `(define ${LONG} = {fn |-> u32| 0})`, [{ text: LONG, severity: "warning" }]],
  ["every use warns", `(${LONG} ${LONG})`, [{ text: LONG, severity: "warning" }, { text: LONG, severity: "warning" }]],
  ["each part of a qualified name counts alone", `(print ${AT_LIMIT}.${AT_LIMIT})`, []],
  ["the long part of a qualified name warns", `(print jane.${LONG})`, [{ text: LONG, severity: "warning" }]],
  ["a path segment counts alone", `(mod geometry::${LONG})`, [{ text: LONG, severity: "warning" }]],
  ["characters, not bytes", `(define ${"é".repeat(30)} = 1)`, []],
  ["strings are not identifiers", `(print "${LONG}")`, []],
  ["comments are not code", `; ${LONG}`, []],
  [";!! allow silences the file", `;!! allow long_identifier\n(define ${LONG} = 1)\n(define b = ${LONG})`, []],
  [";!! deny makes it an error", `;!! deny long_identifier\n(define ${LONG} = 1)`, [{ text: LONG, severity: "error" }]],
  ["another lint's command changes nothing", `;!! allow naming\n(define ${LONG} = 1)`, [{ text: LONG, severity: "warning" }]],
  [
    ";! allow covers its item only",
    `;: Counts.\n;! allow long_identifier\n(define ${LONG} = {fn |-> u32|\n    0})\n(define b = ${LONG})`,
    [{ text: LONG, severity: "warning" }],
  ],
  [
    "the innermost command wins",
    `;!! deny long_identifier\n;! warn long_identifier\n(define ${LONG} = 1)`,
    [{ text: LONG, severity: "warning" }],
  ],
  [
    ";! on a field covers that field",
    `(struct S |\n    ;! allow long_identifier\n    ${LONG} : u32\n    other_${LONG} : u32|)`,
    [{ text: `other_${LONG}`, severity: "warning" }],
  ],
  ["a doc example is checked", `;: example:\n;:   (${LONG} 1)`, [{ text: LONG, severity: "warning" }]],
  ["a doc example does not see the file's ;!!", `;!! allow long_identifier\n;: example:\n;:   (${LONG} 1)`, [{ text: LONG, severity: "warning" }]],
  ["a spec example that states its warning", `(define ${LONG} = 1)\n    ; warning: too long  [#long_identifier]`, [], { spec: true }],
  [
    "a program's comment does not quiet its line",
    `(define ${LONG} = 1)\n    ; warning: too long  [#long_identifier]`,
    [{ text: LONG, severity: "warning" }],
  ],
];

let failed = 0;
for (const [name, input, expected, options] of CASES) {
  try {
    const issues = checkLints(input, options);
    const got = issues.map((i) => ({ text: input.slice(i.start, i.end), severity: i.severity }));
    assert.deepStrictEqual(got, expected);
    for (const i of issues) assert.strictEqual(i.lint, "long_identifier");
  } catch (e) {
    failed++;
    console.error(`FAIL ${name}\n${e.message}\n`);
  }
}
console.log(failed ? `${failed} failed` : `all ${CASES.length} passed`);
process.exit(failed ? 1 : 0);
