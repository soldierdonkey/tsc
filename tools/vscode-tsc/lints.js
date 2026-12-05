"use strict";
// Lints other than layout, following the spec's lints (#lints). No dependency on
// vscode, so it can be run and tested with plain node.
//
// checkLints(text, { spec }) returns issues:
//   { start, end, message, severity: "warning" | "error", lint }
// start/end are offsets of the range to underline. spec is true for a spec
// document (.tscd), whose notation and stated outcomes are not checked, as
// for whitespace. Lint commands (#lint_command_form)
// for a lint are honored: ;!! for the whole file, ;! for the item below.
//
// Lints checked:
//   long_identifier  an identifier longer than 30 characters (#long_identifier)

const { lex, annotate, lineStartsOf, lineOf, quietLines, exampleBlocks } = require("./whitespace");

const LONG_IDENTIFIER_LIMIT = 30;
const LINT_COMMAND = /^;(!!?)\s+(allow|warn|deny)\s+([a-z_]+)/;

// The level of each lint, for the whole file and for single items. An
// item's ;! lines sit directly above it, among its doc's ;: lines (#lint_after_doc).
// The item runs from its first token to its closer if it opens a form, or
// to the end of its line otherwise (a field or variant).
function lintLevels(tokens) {
  const file = new Map(); // lint -> level
  const items = []; // { lint, level, from, to } as offsets
  for (const t of tokens) {
    if (t.kind !== "comment") continue;
    const m = LINT_COMMAND.exec(t.text);
    if (!m) continue;
    const [, bangs, level, lint] = m;
    if (bangs === "!!") {
      file.set(lint, level);
      continue;
    }
    // Skip the rest of the comment lines directly below, to the item.
    let k = t.index + 1, line = t.line;
    while (tokens[k] && tokens[k].kind === "comment" && tokens[k].line === line + 1) line = tokens[k++].line;
    const item = tokens[k];
    if (!item || item.line !== line + 1) continue; // attaches to nothing
    let end = item.end;
    if (item.role === "open") {
      const depth = item.stackAtStart.length;
      for (let j = k + 1; j < tokens.length; j++) {
        if (tokens[j].kind !== "comment" && tokens[j].stackAtStart.length <= depth) break;
        end = tokens[j].end;
      }
    } else {
      for (let j = k + 1; j < tokens.length && tokens[j].line === item.line; j++) end = tokens[j].end;
    }
    items.push({ lint, level, from: item.start, to: end });
  }
  // The innermost item wins (#closest_command_wins), then the file, then warn.
  return (lint, offset) => {
    let best = null;
    for (const it of items) {
      if (it.lint === lint && it.from <= offset && offset < it.to && (!best || it.from >= best.from)) best = it;
    }
    return best ? best.level : file.get(lint) || "warn";
  };
}

function lintCode(text, { spec = false } = {}) {
  const starts = lineStartsOf(text);
  const tokens = lex(text);
  annotate(text, tokens, starts);
  const levelOf = lintLevels(tokens);
  const quiet = spec ? quietLines(text, starts, tokens) : new Set();

  const issues = [];
  for (const t of tokens) {
    if (t.sub !== "ident") continue;
    const length = [...t.text].length;
    if (length <= LONG_IDENTIFIER_LIMIT) continue;
    if (quiet.has(lineOf(starts, t.start))) continue;
    const level = levelOf("long_identifier", t.start);
    if (level === "allow") continue;
    issues.push({
      start: t.start,
      end: t.end,
      message: `${t.text} has ${length} characters; the limit is ${LONG_IDENTIFIER_LIMIT} (#long_identifier)`,
      severity: level === "deny" ? "error" : "warning",
      lint: "long_identifier",
    });
  }
  return issues;
}

// Each doc example (#doc_examples) is a program of its own, so it is checked with
// only its own lint commands.
function checkLints(text, options = {}) {
  const issues = lintCode(text, options);
  for (const { lines } of exampleBlocks(text)) {
    const sub = lines.map((l) => l.code).join("\n");
    const subStarts = lineStartsOf(sub);
    const map = (offset) => {
      const l = lineOf(subStarts, offset);
      return lines[l].start + lines[l].prefix + (offset - subStarts[l]);
    };
    for (const issue of lintCode(sub, options)) issues.push({ ...issue, start: map(issue.start), end: map(issue.end) });
  }
  return issues.sort((x, y) => x.start - y.start);
}

module.exports = { checkLints, LONG_IDENTIFIER_LIMIT };
