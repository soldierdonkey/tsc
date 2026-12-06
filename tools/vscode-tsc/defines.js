"use strict";
// Top-level defines (#define), with their signatures and docs (#doc_comments),
// for hovers and signature help. No dependency on vscode, so it can be run
// and tested with plain node.
//
// scanDefines(text) returns, for each top-level (define ...):
//   { name, start, end, line, formStart, formEnd, docStart,
//     annotation,  the text after :, or null
//     value,       the value's text, whitespace collapsed
//     fn,          null for a value define, else
//                  { forall, params: [{ name, type, default, named }], output }
//                  (a param's name is null when the define's value is not a
//                  fn literal and its type is a function type, #positional_param_entries)
//     doc }        null, or { summary, entries: [{ word, names, text }] }
//                  (an example entry's text is its code)
// mods(text) returns the module prefixes the file binds (#mod): [{ prefix, path }].
// nameAt(text, offset) returns the name or path under offset, in code or in a
//   doc (;:) line: { name, start, end }, or null.
// callAt(text, offset) returns the call around offset (#calls):
//   { head, headStart, positional, named }: positional is the index of the
//   positional argument at offset, or null when offset is at a binding
//   name = value, whose name is then in named.
// pickDefine(defs, offset) picks, among defines of one name in one file, the
//   one offset is in (doc included), else the closest above, else the first.

const { lex, annotate, lineStartsOf, lineOf } = require("./whitespace");

const ENTRY = /^(type|law|param|default|field|variant|returns|errors|panics|example)((?:\s+[^\s:]+)*)\s*:\s?(.*)$/;
const NAME_PART = "[\\p{L}_][\\p{L}\\p{N}_]*";
const PATH = new RegExp(`${NAME_PART}(?:::${NAME_PART})*`, "gu");
const MOD = new RegExp(`\\(mod\\s+(?:(${NAME_PART}(?:::${NAME_PART})*)\\s*=\\s*)?(${NAME_PART}(?:::${NAME_PART})*)\\s*\\)`, "gu");

const squash = (s) => s.replace(/\s+/g, " ").trim();

function tokensOf(text) {
  const tokens = lex(text);
  const starts = lineStartsOf(text);
  annotate(text, tokens, starts);
  return { tokens, starts };
}

// The index of the token that closes the one opened at k.
function closerOf(tokens, k) {
  let depth = 0;
  for (let j = k; j < tokens.length; j++) {
    const t = tokens[j];
    if (t.kind === "comment") continue;
    if (t.role === "open") depth++;
    else if (t.role === "close" && --depth === 0) return j;
  }
  return tokens.length - 1;
}

// One form from token k, skipping comments: an atom, a bracketed form, or a
// path or field access joined by . and ::. Returns the index after it.
function formEnd(tokens, k) {
  let j = k;
  for (;;) {
    while (tokens[j] && tokens[j].kind === "comment") j++;
    if (!tokens[j]) return j;
    j = tokens[j].role === "open" ? closerOf(tokens, j) + 1 : j + 1;
    if (tokens[j] && tokens[j].kind === "join" && tokens[j].start === tokens[j - 1].end) j++;
    else return j;
  }
}

const slice = (text, tokens, from, to) => (from < to ? squash(text.slice(tokens[from].start, tokens[to - 1].end)) : "");

// The parameters and output of a signature |...|, between tokens from and to.
function parseSignature(text, tokens, from, to) {
  const params = [];
  let named = false, output = null;
  let k = from;
  while (k < to) {
    const t = tokens[k];
    if (t.kind === "comment") { k++; continue; }
    if (t.text === "@") { named = true; k++; continue; }
    if (t.text === "->") { output = slice(text, tokens, k + 1, to); break; }
    const p = { name: t.text, type: null, default: null, named };
    k++;
    if (tokens[k] && tokens[k].text === ":") {
      const e = formEnd(tokens, k + 1);
      p.type = slice(text, tokens, k + 1, e);
      k = e;
    }
    if (tokens[k] && tokens[k].text === "=") {
      const e = formEnd(tokens, k + 1);
      p.default = slice(text, tokens, k + 1, e);
      k = e;
    }
    params.push(p);
  }
  return { params, output };
}

// The inputs and output of a function type [A B -> C], or null.
function parseFunctionType(text, tokens, from, to) {
  if (to - from < 2 || tokens[from].text !== "[") return null;
  const close = closerOf(tokens, from);
  if (close !== to - 1) return null;
  const params = [];
  let k = from + 1;
  while (k < close) {
    if (tokens[k].text === "->") return { forall: null, params, output: slice(text, tokens, k + 1, close) };
    if (tokens[k].text === "forall") return null;
    const e = formEnd(tokens, k);
    params.push({ name: null, type: slice(text, tokens, k, e), default: null, named: false });
    k = e;
  }
  return null;
}

// The doc lines directly above line (#doc_above_declaration), skipping the
// item's lint commands (#lint_after_doc).
function docAbove(text, starts, line) {
  const lineText = (i) => text.slice(starts[i], i + 1 < starts.length ? starts[i + 1] - 1 : text.length).replace(/\r$/, "");
  let i = line - 1;
  while (i >= 0 && /^\s*;!/.test(lineText(i))) i--;
  const lines = [];
  while (i >= 0 && /^\s*;:(?!:)/.test(lineText(i))) lines.unshift(lineText(i--).replace(/^\s*;:/, ""));
  if (!lines.length) return null;
  return { docStart: starts[i + 1], doc: parseDoc(lines) };
}

// A doc's summary and entries (#doc_entries), from its lines without ;:.
function parseDoc(lines) {
  const doc = { summary: "", entries: [] };
  let current = null, summary = [];
  const finish = () => {
    if (!current) return;
    if (current.word === "example") {
      const code = current.lines.filter((l, i, all) => l.trim() || (i > 0 && i < all.length - 1));
      const indent = Math.min(...code.filter((l) => l.trim()).map((l) => l.match(/^ */)[0].length));
      current.text = code.map((l) => l.slice(Number.isFinite(indent) ? indent : 0).trimEnd()).join("\n").trim();
    } else current.text = squash(current.lines.join(" "));
    delete current.lines;
    doc.entries.push(current);
  };
  for (const raw of lines) {
    const m = ENTRY.exec(raw.trim());
    if (m && (m[1] !== "example" || /^(\s+(main|compile))*$/.test(m[2]))) {
      finish();
      current = { word: m[1], names: m[2].trim() ? m[2].trim().split(/\s+/) : [], lines: [m[3]] };
      if (m[1] === "example") current.lines = [];
    } else if (current) current.lines.push(current.word === "example" ? raw : raw.trim());
    else summary.push(raw.trim());
  }
  finish();
  doc.summary = squash(summary.join(" "));
  return doc;
}

function scanDefines(text) {
  const { tokens, starts } = tokensOf(text);
  const out = [];
  for (let k = 0; k < tokens.length; k++) {
    const t = tokens[k];
    if (t.text !== "(" || t.stackAtStart.length || t.role !== "open") continue;
    const kw = tokens[k + 1], name = tokens[k + 2];
    if (!kw || kw.text !== "define" || !name || name.sub !== "ident") continue;
    const close = closerOf(tokens, k);
    let j = k + 3, annotation = null, annFrom = 0, annTo = 0;
    if (tokens[j] && tokens[j].text === ":") {
      annFrom = j + 1;
      annTo = formEnd(tokens, annFrom);
      annotation = slice(text, tokens, annFrom, annTo);
      j = annTo;
    }
    let value = "", fn = null;
    if (tokens[j] && tokens[j].text === "=") {
      value = slice(text, tokens, j + 1, close);
      const v = j + 1;
      if (tokens[v] && tokens[v].text === "{" && tokens[v + 1] && tokens[v + 1].text === "fn") {
        let s = v + 2;
        if (tokens[s] && tokens[s].sub === "ident" && tokens[s].text !== "forall") s++; // a named fn (#named_functions)
        let forall = null;
        if (tokens[s] && tokens[s].text === "[" && tokens[s + 1] && tokens[s + 1].text === "forall") {
          const e = closerOf(tokens, s) + 1;
          forall = slice(text, tokens, s, e);
          s = e;
        }
        if (tokens[s] && tokens[s].text === "|") {
          const e = closerOf(tokens, s);
          fn = { forall, ...parseSignature(text, tokens, s + 1, e) };
        }
      }
    }
    if (!fn && annotation) fn = parseFunctionType(text, tokens, annFrom, annTo);
    const above = docAbove(text, starts, t.line);
    // No fn literal and no annotation: the doc's param 1:, param 2: ... and
    // returns: say it is a function (#positional_param_entries), of unknown types.
    if (!fn && above && above.doc.entries.some((e) => e.word === "returns")) {
      const count = above.doc.entries.filter((e) => e.word === "param" && /^\d+$/.test(e.names[0] || "")).length;
      fn = { forall: null, params: Array.from({ length: count }, () => ({ name: null, type: "_", default: null, named: false })), output: "_" };
    }
    out.push({
      name: name.text,
      start: name.start,
      end: name.end,
      line: lineOf(starts, name.start),
      formStart: t.start,
      formEnd: tokens[close].end,
      docStart: above ? above.docStart : t.start,
      annotation,
      value,
      fn,
      doc: above ? above.doc : null,
    });
    k = close;
  }
  return out;
}

function mods(text) {
  const out = [];
  for (const m of text.replace(/;[^\n]*/g, "").matchAll(MOD)) {
    const path = m[2];
    out.push({ prefix: m[1] || path.split("::").pop(), path });
  }
  return out;
}

// The name or path under offset. In a comment, only a doc line counts.
function nameAt(text, offset) {
  const lineStart = text.lastIndexOf("\n", offset - 1) + 1;
  let lineEnd = text.indexOf("\n", offset);
  if (lineEnd < 0) lineEnd = text.length;
  const line = text.slice(lineStart, lineEnd);
  const at = offset - lineStart;
  // Where the line's comment starts, and the strings before it.
  let quote = null, comment = -1;
  const strings = [];
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (quote) {
      if (c === "\\") i++;
      else if (c === quote.c) { strings.push([quote.at, i + 1]); quote = null; }
      continue;
    }
    if (c === '"' || c === "'" || c === "`") quote = { c, at: i };
    else if (c === ";") { comment = i; break; }
  }
  if (quote) strings.push([quote.at, line.length]);
  if (comment >= 0 && at > comment && !/^;:/.test(line.slice(comment))) return null;
  if (comment < 0 || at <= comment) {
    if (strings.some(([a, b]) => a < at && at < b)) return null;
  }
  for (const m of line.matchAll(PATH)) {
    const a = m.index, b = a + m[0].length;
    if (a <= at && at <= b) {
      if (comment >= 0 && a < comment && b > comment) continue;
      return { name: m[0], start: lineStart + a, end: lineStart + b };
    }
  }
  return null;
}

// The call whose argument list holds offset.
function callAt(text, offset) {
  const before = text.slice(0, offset);
  const { tokens, starts } = tokensOf(before);
  const last = tokens[tokens.length - 1];
  if (last && last.kind === "comment") return null;
  if (last && last.sub === "string" && (last.text.length < 2 || !last.text.endsWith(last.text[0]))) return null; // in an open string
  const stack = last ? stackAfter(last) : [];
  const top = stack[stack.length - 1];
  if (!top || (top.kind !== "(" && top.kind !== "{")) return null;
  const open = top.opener;
  const headTok = tokens[open + 1];
  if (!headTok || headTok.sub !== "ident" || headTok.text === "fn") return null;
  const headEnd = formEnd(tokens, open + 1);
  const head = text.slice(headTok.start, tokens[headEnd - 1].end);
  if (!/^[\p{L}_][\p{L}\p{N}_]*(::[\p{L}_][\p{L}\p{N}_]*)*$/u.test(head)) return null;
  if (offset <= tokens[headEnd - 1].end) return null; // still on the head
  let positional = 0, named = null, k = headEnd, seenArg = false, current = null;
  while (k < tokens.length) {
    const t = tokens[k];
    if (t.kind === "comment") { k++; continue; }
    // Type arguments come first (#type_arguments): skip them.
    if (!seenArg && t.text === "[") {
      k = formEnd(tokens, k);
      current = { kind: "type", end: tokens[k - 1].end };
      continue;
    }
    seenArg = true;
    if (t.text === "=" && current && current.kind === "pos") {
      positional--;
      named = current.name;
      const e = formEnd(tokens, k + 1);
      current = { kind: "named", name: named, end: e > k + 1 ? tokens[e - 1].end : t.end, open: e === k + 1 };
      k = e;
      continue;
    }
    const e = formEnd(tokens, k);
    current = { kind: "pos", name: t.text, end: tokens[e - 1].end, index: positional++ };
    k = e;
  }
  // Is offset at the last form (touching it) or after it?
  const touching = current && offset <= current.end;
  if (current && current.kind === "named" && (touching || current.open)) return { head, headStart: headTok.start, positional: null, named: current.name };
  if (current && current.kind === "pos" && touching) return { head, headStart: headTok.start, positional: current.index, named: null };
  return { head, headStart: headTok.start, positional, named: null };
}

// The open brackets just after token t, as annotate keeps them.
function stackAfter(t) {
  const stack = t.stackAtStart.slice();
  if (t.kind !== "bracket") return stack;
  if (t.role === "open") {
    stack.push({ kind: t.text, opener: t.index });
    return stack;
  }
  const want = { ")": "(", "]": "[", "}": "{", "|": "|" }[t.text];
  const at = stack.map((e) => e.kind).lastIndexOf(want);
  if (at >= 0) stack.length = at;
  return stack;
}

function pickDefine(defs, offset) {
  const inside = defs.find((d) => d.docStart <= offset && offset <= d.formEnd);
  if (inside) return inside;
  const above = defs.filter((d) => d.formEnd < offset);
  return above.length ? above[above.length - 1] : defs[0] || null;
}

// The signature as written, one line: name |x : T y : U = 1 @ z : V -> W|,
// with the [start, end) of each parameter in it.
function signatureLabel(def) {
  const fn = def.fn;
  let label = def.name + " ";
  if (fn.forall) label += fn.forall + " ";
  const ranges = [];
  const anonymous = !def.value.startsWith("{fn");
  label += anonymous ? "[" : "|";
  let wasNamed = false;
  fn.params.forEach((p, i) => {
    if (i) label += " ";
    if (p.named && !wasNamed) { label += "@ "; wasNamed = true; }
    const text = p.name === null ? p.type : `${p.name}${p.type ? " : " + p.type : ""}${p.default !== null ? " = " + p.default : ""}`;
    ranges.push([label.length, label.length + text.length]);
    label += text;
  });
  label += `${fn.params.length ? " " : ""}-> ${fn.output || "_"}${anonymous ? "]" : "|"}`;
  return { label, ranges };
}

// The define as code: (define name = {fn ... |...| …}), or the value in full
// when it is short.
function defineCode(def) {
  if (def.fn && def.value.startsWith("{fn")) {
    const { label } = signatureLabel(def);
    const sig = label.slice(def.name.length + 1);
    const named = /^\{fn\s+([\p{L}_][\p{L}\p{N}_]*)\s/u.exec(def.value);
    const fnName = named && named[1] !== "forall" ? named[1] + " " : "";
    return `(define ${def.name}${def.annotation ? " : " + def.annotation : ""} = {fn ${fnName}${sig} …})`;
  }
  const value = def.value.length > 60 ? "…" : def.value;
  return `(define ${def.name}${def.annotation ? " : " + def.annotation : ""} = ${value})`;
}

// The doc entry for parameter i of a function define, or null.
function paramDoc(def, i) {
  if (!def.doc) return null;
  const p = def.fn.params[i];
  const key = p.name === null ? String(i + 1) : p.name;
  const find = (word) => def.doc.entries.find((e) => e.word === word && e.names.includes(key));
  const param = find("param"), dflt = find("default");
  if (!param && !dflt) return null;
  return { param: param ? param.text : null, default: dflt ? dflt.text : null };
}

module.exports = { scanDefines, mods, nameAt, callAt, pickDefine, signatureLabel, defineCode, paramDoc, parseDoc };
