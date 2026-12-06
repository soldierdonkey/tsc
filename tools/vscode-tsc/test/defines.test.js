// Run: node test/defines.test.js
"use strict";
const assert = require("assert");
const { scanDefines, mods, nameAt, callAt, pickDefine, signatureLabel, defineCode, paramDoc } = require("../defines");

let failed = 0;
function test(name, fn) {
  try {
    fn();
  } catch (e) {
    failed++;
    console.log(`FAIL ${name}\n  ${e.message.split("\n").join("\n  ")}`);
  }
}

const one = (text) => {
  const defs = scanDefines(text);
  assert.strictEqual(defs.length, 1, `${defs.length} defines`);
  return defs[0];
};

// offset of the | marker, and the text without it
const at = (marked) => ({ offset: marked.indexOf("|"), text: marked.replace("|", "") });

const DOCUMENTED = `;: Adds y to x.
;: param x: the starting value
;: param y: how much to add,
;:   at most 10
;: default y: adds 5
;: returns: the sum
;: example main:
;:   (add_some 2 3)  ; returns: 5
;!  allow long_identifier
(define add_some = {fn |x : u32 y : u32 = 5 -> u32|
    (+ x y)})`;

test("a fn define: name, params, output", () => {
  const d = one(DOCUMENTED);
  assert.strictEqual(d.name, "add_some");
  assert.deepStrictEqual(d.fn.params, [
    { name: "x", type: "u32", default: null, named: false },
    { name: "y", type: "u32", default: "5", named: false },
  ]);
  assert.strictEqual(d.fn.output, "u32");
  assert.strictEqual(d.line, 9);
});

test("the doc above, past lint commands", () => {
  const d = one(DOCUMENTED);
  assert.strictEqual(d.doc.summary, "Adds y to x.");
  assert.deepStrictEqual(d.doc.entries.map((e) => [e.word, e.names, e.text]), [
    ["param", ["x"], "the starting value"],
    ["param", ["y"], "how much to add, at most 10"],
    ["default", ["y"], "adds 5"],
    ["returns", [], "the sum"],
    ["example", ["main"], "(add_some 2 3)  ; returns: 5"],
  ]);
  assert.deepStrictEqual(paramDoc(d, 1), { param: "how much to add, at most 10", default: "adds 5" });
  assert.strictEqual(d.docStart, 0);
});

test("a blank line cuts the doc off", () => {
  assert.strictEqual(one(";: Ten.\n\n(define TEN = 10)").doc, null);
});

test("a summary line starting with an entry word is text", () => {
  assert.deepStrictEqual(one(";: Returns the first item.\n(define f = {fn |-> u32| 0})").doc, { summary: "Returns the first item.", entries: [] });
});

test("forall, a named fn, bracketed and path types, @ and fn defaults", () => {
  const d = one("(define f = {fn go [forall T with [Ord T]] |xs : [List T] m : matrix::Matrix @ by : [T -> T] = {fn |y : T -> T| y} -> [Option T]| xs})");
  assert.strictEqual(d.fn.forall, "[forall T with [Ord T]]");
  assert.deepStrictEqual(d.fn.params, [
    { name: "xs", type: "[List T]", default: null, named: false },
    { name: "m", type: "matrix::Matrix", default: null, named: false },
    { name: "by", type: "[T -> T]", default: "{fn |y : T -> T| y}", named: true },
  ]);
  assert.strictEqual(d.fn.output, "[Option T]");
  const { label, ranges } = signatureLabel(d);
  assert.strictEqual(label, "f [forall T with [Ord T]] |xs : [List T] m : matrix::Matrix @ by : [T -> T] = {fn |y : T -> T| y} -> [Option T]|");
  assert.deepStrictEqual(ranges.map(([a, b]) => label.slice(a, b)), ["xs : [List T]", "m : matrix::Matrix", "by : [T -> T] = {fn |y : T -> T| y}"]);
  assert.strictEqual(defineCode(d), "(define f = {fn go [forall T with [Ord T]] |xs : [List T] m : matrix::Matrix @ by : [T -> T] = {fn |y : T -> T| y} -> [Option T]| …})");
});

test("a value define has no fn", () => {
  const d = one("(define LIMIT : u32 = (+ 2 5))");
  assert.strictEqual(d.fn, null);
  assert.strictEqual(d.annotation, "u32");
  assert.strictEqual(defineCode(d), "(define LIMIT : u32 = (+ 2 5))");
});

test("a function type annotation gives positional params", () => {
  const d = one(";: Adds.\n;: param 1: the first\n;: param 2: the second\n;: returns: the sum\n(define sum_u32 : [u32 u32 -> u32] = + [u32])");
  assert.deepStrictEqual(d.fn.params.map((p) => [p.name, p.type]), [[null, "u32"], [null, "u32"]]);
  assert.strictEqual(signatureLabel(d).label, "sum_u32 [u32 u32 -> u32]");
  assert.deepStrictEqual(paramDoc(d, 1), { param: "the second", default: null });
});

test("no annotation: param 1: entries and returns: make a function", () => {
  const d = one(";: Adds.\n;: param 1: the first\n;: param 2: the second\n;: returns: the sum\n(define sum_u32 = + [u32])");
  assert.strictEqual(signatureLabel(d).label, "sum_u32 [_ _ -> _]");
});

test("only top-level defines", () => {
  assert.deepStrictEqual(scanDefines("(do (define X : u32 = 1) X)\n; (define Y = 2)\n(define Z = \"(define W = 3)\")").map((d) => d.name), ["Z"]);
});

test("mod prefixes", () => {
  assert.deepStrictEqual(mods("(mod linalg::matrix)\n(mod shapes::square = geometry::shapes::square)\n; (mod nope)"), [
    { prefix: "matrix", path: "linalg::matrix" },
    { prefix: "shapes::square", path: "geometry::shapes::square" },
  ]);
});

test("nameAt: code, paths, doc lines, not comments or strings", () => {
  const name = (marked) => {
    const { text, offset } = at(marked);
    const r = nameAt(text, offset);
    return r && r.name;
  };
  assert.strictEqual(name("(add_s|ome 1 2)"), "add_some");
  assert.strictEqual(name("(add_some| 1 2)"), "add_some");
  assert.strictEqual(name("(matrix::ma|trix_mul a b)"), "matrix::matrix_mul");
  assert.strictEqual(name(";:   (add_s|ome 1 2)"), "add_some");
  assert.strictEqual(name(";: Returns `x|s` doubled."), "xs");
  assert.strictEqual(name("(f 1)  ; calls ad|d_some"), null);
  assert.strictEqual(name('(print "add_so|me")'), null);
});

test("callAt: argument positions", () => {
  const call = (marked) => {
    const { text, offset } = at(marked);
    const c = callAt(text, offset);
    return c && [c.head, c.positional, c.named];
  };
  assert.deepStrictEqual(call("(add_some |"), ["add_some", 0, null]);
  assert.deepStrictEqual(call("(add_some 1|"), ["add_some", 0, null]);
  assert.deepStrictEqual(call("(add_some 1 |"), ["add_some", 1, null]);
  assert.deepStrictEqual(call("(add_some (f 1 2) |)"), ["add_some", 1, null]);
  assert.deepStrictEqual(call("(add_some (f 1 2|) 3)"), ["f", 1, null]);
  assert.deepStrictEqual(call("(head_or [i32] (list 1) |"), ["head_or", 1, null]);
  assert.deepStrictEqual(call("(scale 5 by = |"), ["scale", null, "by"]);
  assert.deepStrictEqual(call("(scale 5 by = 3|"), ["scale", null, "by"]);
  assert.deepStrictEqual(call("(scale by = 3 |"), ["scale", 0, null]);
  assert.deepStrictEqual(call("(matrix::mul a |"), ["matrix::mul", 1, null]);
  assert.deepStrictEqual(call("(f a.b |"), ["f", 1, null]);
  assert.deepStrictEqual(call("(f\n    ; a comment\n    1 |"), ["f", 1, null]);
  assert.strictEqual(call("(add_so|"), null);
  assert.strictEqual(call("(f 1) |"), null);
  assert.strictEqual(call('(f "a |'), null);
  assert.strictEqual(call("(f 1 ; |"), null);
  assert.strictEqual(call("{fn |x : u32 |"), null);
});

test("pickDefine: the one around, else the closest above, else the first", () => {
  const text = ";: One.\n(define a = 1)\n(f a)\n;: Two.\n(define a = 2)\n(f a)";
  const defs = scanDefines(text);
  const pick = (offset) => pickDefine(defs, offset).value;
  assert.strictEqual(pick(text.indexOf("(f a)")), "1");
  assert.strictEqual(pick(text.indexOf(";: Two.") + 1), "2");
  assert.strictEqual(pick(text.lastIndexOf("(f a)")), "2");
  assert.strictEqual(pickDefine(scanDefines("\n\n(define a = 3)"), 0).value, "3");
});

if (failed) {
  console.log(`${failed} failed`);
  process.exit(1);
}
console.log("all defines tests passed");
