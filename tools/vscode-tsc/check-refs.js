#!/usr/bin/env node
"use strict";
// Checks the spec's named ids across the repo: every #id cited in a .tsc or
// .tscd file, or as `#id` in markdown, must be defined exactly once.
//
// Run: node tools/vscode-tsc/check-refs.js [repo root]
// The root defaults to the repo this file sits in. Exits 1 on any issue.

const fs = require("fs");
const path = require("path");
const { fileKind, checkRefs } = require("./refs");

const SKIP = new Set([".git", "node_modules", ".vscode", ".claude"]);

function walk(dir, out) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (SKIP.has(entry.name)) continue;
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walk(full, out);
    else if (fileKind(entry.name)) out.push(full);
  }
  return out;
}

function main() {
  const root = path.resolve(process.argv[2] || path.join(__dirname, "..", ".."));
  const files = walk(root, []).map((full) => ({ path: path.relative(root, full), text: fs.readFileSync(full, "utf8") }));
  const issues = checkRefs(files);
  for (const i of issues) console.log(`${i.path}:${i.line + 1}: ${i.message}`);
  console.log(issues.length ? `${issues.length} issue(s) in ${files.length} files` : `no issues in ${files.length} files`);
  process.exit(issues.length ? 1 : 0);
}

main();
