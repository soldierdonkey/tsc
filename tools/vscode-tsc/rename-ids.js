#!/usr/bin/env node
"use strict";
// Renames the spec's named ids everywhere they are defined or cited: every
// .tsc, .tscd and .md file of the repo.
//
// Run from anywhere:
//   node tools/vscode-tsc/rename-ids.js [options] old new
//   node tools/vscode-tsc/rename-ids.js [options] --map renames.txt
// A map file has one rename per line, "old new" (with or without #); blank
// lines and lines starting with // are skipped. All renames apply at once,
// so a swap or a chain works.
//
// Options:
//   --dry-run     list what would change, write nothing
//   --root DIR    the repo root (default: the repo this file sits in)
//
// Nothing is written if any rename is invalid: an unknown old id, a new
// name that is not snake_case, or one that is already defined. The ref
// check runs on the result. Exits 1 on any error.

const fs = require("fs");
const path = require("path");
const { renameIds, checkRefs, readRepo } = require("./refs");

function fail(message) {
  console.error(message);
  process.exit(1);
}

function parseArgs(argv) {
  const opts = { dryRun: false, root: path.join(__dirname, "..", ".."), map: null, pair: [] };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--dry-run") opts.dryRun = true;
    else if (a === "--root") opts.root = argv[++i];
    else if (a === "--map") opts.map = argv[++i];
    else if (a === "-h" || a === "--help") fail("usage: rename-ids.js [--dry-run] [--root DIR] (old new | --map FILE)");
    else if (a.startsWith("--")) fail(`unknown option ${a}`);
    else opts.pair.push(a);
  }
  return opts;
}

function readMapping(opts) {
  const strip = (s) => s.replace(/^#/, "");
  const mapping = new Map();
  const add = (from, to, where) => {
    if (mapping.has(from)) fail(`${where}: #${from} is renamed twice`);
    if (from !== to) mapping.set(from, to);
  };
  if (opts.map) {
    if (opts.pair.length) fail("give either old new or --map, not both");
    fs.readFileSync(opts.map, "utf8").split("\n").forEach((line, i) => {
      const t = line.trim();
      if (!t || t.startsWith("//")) return;
      const parts = t.split(/\s+/);
      if (parts.length !== 2) fail(`${opts.map}:${i + 1}: expected "old new"`);
      add(strip(parts[0]), strip(parts[1]), `${opts.map}:${i + 1}`);
    });
  } else if (opts.pair.length === 2) {
    add(strip(opts.pair[0]), strip(opts.pair[1]), "arguments");
  } else {
    fail("usage: rename-ids.js [--dry-run] [--root DIR] (old new | --map FILE)");
  }
  return mapping;
}

const opts = parseArgs(process.argv.slice(2));
const root = path.resolve(opts.root);
const mapping = readMapping(opts);
if (!mapping.size) fail("nothing to rename");

const files = readRepo(root);
const { errors, changed } = renameIds(files, mapping);
if (errors.length) fail(errors.join("\n") + "\nnothing written");

for (const c of changed) console.log(`${c.path}: ${c.count} change(s)`);
const total = changed.reduce((n, c) => n + c.count, 0);
const after = files.map((f) => changed.find((c) => c.path === f.path) || f);
const issues = checkRefs(after);
if (opts.dryRun) {
  console.log(`dry run: ${mapping.size} id(s), ${total} change(s) in ${changed.length} file(s); nothing written`);
} else {
  for (const c of changed) fs.writeFileSync(path.join(root, c.path), c.text);
  console.log(`renamed ${mapping.size} id(s): ${total} change(s) in ${changed.length} file(s)`);
}
for (const i of issues) console.log(`${i.path}:${i.line + 1}: ${i.message}`);
if (issues.length) fail(`${issues.length} ref issue(s) after the rename (they were there before it)`);
