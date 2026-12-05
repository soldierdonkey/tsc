"use strict";
// Named ids in the spec: where each is defined, where each is cited, and
// which citations name nothing. No dependency on vscode, so it can be run
// and tested with plain node; check-refs.js and extension.js use it.
//
// An id is #name, name in snake_case. It is defined
//   - at the end of a header:  ;;; option and result #option_result
//     (before a trailing (todo) or (old todo), if there is one)
//   - first on a rule bullet:  ; - #outcome_category The first word ...
// Any other #name in a comment of a .tsc or .tscd file cites one, as in
// (#option_result) or the example tag [#outcome_category]. In markdown, a
// citation is a code span holding only the id: `#option_result`.
//
// scan(text, kind) returns { defs, refs }, each a list of
//   { id, start, end, line }  (start and end are offsets of #name)
// with defs also carrying kind: "header" | "rule".
// checkRefs(files) returns issues for unknown and duplicate ids.

const NAME = "[a-z][a-z0-9_]*";
const ID = new RegExp(`(?<![\\w#&])#(${NAME})(?![\\w#])`, "g");
const HEADER = new RegExp(`^;{2,}(?![:!;])(?:.*\\s)?#(${NAME})\\s*(?:\\((?:old )?todo\\)\\s*)?$`);
const RULE = new RegExp(`^;(\\s+)-\\s+#(${NAME})(?=\\s|$)`);
const MD_REF = new RegExp("`#(" + NAME + ")`", "g");
const FENCE = /^\s*(```|~~~)/;

const isName = (name) => new RegExp(`^${NAME}$`).test(name);

function fileKind(path) {
  if (path.endsWith(".tscd")) return "tscd";
  if (path.endsWith(".tsc")) return "tsc";
  if (path.endsWith(".md")) return "markdown";
  return null;
}

function lineStarts(text) {
  const starts = [0];
  for (let i = 0; i < text.length; i++) if (text[i] === "\n") starts.push(i + 1);
  return starts;
}

// The comments of a .tsc or .tscd file: { line, start, text, whole }, where
// start is the offset of the ; and whole says nothing but whitespace comes
// before it on its line. Strings and chars are skipped, also across lines.
function comments(text) {
  const out = [];
  let quote = null, line = 0, lineStart = 0, code = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (c === "\n") {
      line++;
      lineStart = i + 1;
      code = false;
      continue;
    }
    if (quote) {
      if (c === "\\") i++;
      else if (c === quote) quote = null;
      continue;
    }
    if (c === ";") {
      let end = text.indexOf("\n", i);
      if (end < 0) end = text.length;
      const body = text.slice(i, end).replace(/\r$/, "");
      out.push({ line, start: i, text: body, whole: !code });
      i = end - 1;
      continue;
    }
    if (c === '"' || c === "`") quote = c;
    else if (c === "'" && /^'(?:\\.[^']*|[^'\\])'/.test(text.slice(i, i + 12))) quote = c;
    if (c !== " " && c !== "\t" && c !== "\r") code = true;
  }
  return out;
}

function scanCode(text) {
  const defs = [], refs = [];
  for (const cm of comments(text)) {
    let defAt = -1;
    if (cm.whole) {
      const h = HEADER.exec(cm.text);
      const r = !h && RULE.exec(cm.text);
      if (h) {
        defAt = cm.text.lastIndexOf("#" + h[1]);
        defs.push({ id: h[1], start: cm.start + defAt, end: cm.start + defAt + 1 + h[1].length, line: cm.line, kind: "header" });
      } else if (r) {
        defAt = cm.text.indexOf("#");
        defs.push({ id: r[2], start: cm.start + defAt, end: cm.start + defAt + 1 + r[2].length, line: cm.line, kind: "rule", indent: r[1].length });
      }
    }
    for (const m of cm.text.matchAll(ID)) {
      if (m.index === defAt) continue;
      refs.push({ id: m[1], start: cm.start + m.index, end: cm.start + m.index + m[0].length, line: cm.line });
    }
  }
  return { defs, refs };
}

function scanMarkdown(text) {
  const refs = [];
  let fenced = false, offset = 0, line = 0;
  for (const l of text.split("\n")) {
    if (FENCE.test(l)) fenced = !fenced;
    else if (!fenced) {
      for (const m of l.matchAll(MD_REF)) {
        const start = offset + m.index + 1;
        refs.push({ id: m[1], start, end: start + 1 + m[1].length, line });
      }
    }
    offset += l.length + 1;
    line++;
  }
  return { defs: [], refs };
}

function scan(text, kind) {
  if (kind === "markdown") return scanMarkdown(text);
  if (kind === "tsc" || kind === "tscd") return scanCode(text);
  return { defs: [], refs: [] };
}

// The lines that define an id, for a hover: a rule's bullet and the lines
// that continue it; a header and its entry, up to the next header or
// maxLines lines.
function definitionText(text, def, maxLines = 14) {
  const lines = text.split("\n").map((l) => l.replace(/\r$/, ""));
  const out = [lines[def.line]];
  for (let i = def.line + 1; i < lines.length && out.length < maxLines; i++) {
    const l = lines[i];
    if (def.kind === "rule") {
      // A continuation, or a nested bullet, sits at least two columns past
      // the bullet's -.
      const m = /^\s*;( *)\S/.exec(l);
      if (!m || m[1].length < def.indent + 2) break;
    } else if (/^\s*;{2,}(?![:!])/.test(l)) break;
    out.push(l);
  }
  while (out.length > 1 && out[out.length - 1].trim() === "") out.pop();
  return out.join("\n");
}

// Every definition of each id: Map id -> [{ path, ...def }].
function definitions(scanned) {
  const byId = new Map();
  for (const { path, defs } of scanned) {
    for (const d of defs) {
      if (!byId.has(d.id)) byId.set(d.id, []);
      byId.get(d.id).push({ path, ...d });
    }
  }
  return byId;
}

// files: [{ path, text }]. Returns [{ path, start, end, line, id, message,
// severity }]: a citation of an id that is defined nowhere, and every
// definition of an id defined more than once.
function checkRefs(files) {
  const scanned = files.map((f) => ({ path: f.path, ...scan(f.text, fileKind(f.path)) }));
  const byId = definitions(scanned);
  const issues = [];
  for (const [id, defs] of byId) {
    if (defs.length < 2) continue;
    for (const d of defs) {
      const others = defs.filter((o) => o !== d).map((o) => `${o.path}:${o.line + 1}`);
      issues.push({ path: d.path, start: d.start, end: d.end, line: d.line, id, severity: "error", message: `#${id} is defined more than once (also ${others.join(", ")})` });
    }
  }
  for (const { path, refs } of scanned) {
    for (const r of refs) {
      if (!byId.has(r.id)) issues.push({ path, start: r.start, end: r.end, line: r.line, id: r.id, severity: "error", message: `#${r.id} names no header or rule` });
    }
  }
  return issues.sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : a.start - b.start));
}

// Renames ids everywhere they are defined or cited. files: [{ path, text }];
// mapping: Map old -> new (names without #). Renames apply all at once, so
// a swap (a -> b, b -> a) or a chain works. Returns { errors, changed },
// changed being [{ path, text, count }] for the files that change. Nothing
// changes when there is any error.
function renameIds(files, mapping) {
  const errors = [];
  const scanned = files.map((f) => ({ ...f, ...scan(f.text, fileKind(f.path)) }));
  const byId = definitions(scanned);
  const news = new Map(); // new -> old
  for (const [from, to] of mapping) {
    if (!isName(from)) errors.push(`#${from} is not snake_case`);
    if (!isName(to)) errors.push(`#${to} is not snake_case`);
    if (!byId.has(from)) errors.push(`#${from} is not defined`);
    if (news.has(to)) errors.push(`#${news.get(to)} and #${from} would both become #${to}`);
    news.set(to, from);
    if (byId.has(to) && !mapping.has(to)) errors.push(`#${to} is already defined, and #${from} would become it`);
  }
  if (errors.length) return { errors, changed: [] };
  const changed = [];
  for (const f of scanned) {
    const items = [...f.defs, ...f.refs].filter((x) => mapping.has(x.id)).sort((a, b) => b.start - a.start);
    if (!items.length) continue;
    let text = f.text;
    for (const x of items) text = text.slice(0, x.start + 1) + mapping.get(x.id) + text.slice(x.end);
    changed.push({ path: f.path, text, count: items.length });
  }
  return { errors, changed };
}

// Every .tsc, .tscd and .md file under root, for the command-line tools:
// [{ path (relative to root), full, text }].
const SKIP_DIRS = new Set([".git", "node_modules", ".vscode", ".claude"]);
function readRepo(root) {
  const fs = require("fs");
  const path = require("path");
  const out = [];
  const walk = (dir) => {
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      if (SKIP_DIRS.has(entry.name)) continue;
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) walk(full);
      else if (fileKind(entry.name)) out.push({ path: path.relative(root, full), full, text: fs.readFileSync(full, "utf8") });
    }
  };
  walk(root);
  return out;
}

module.exports = { NAME, isName, fileKind, lineStarts, comments, scan, definitionText, definitions, checkRefs, renameIds, readRepo };
