#!/usr/bin/env node
"use strict";
// Checks the spec's named ids across the repo: every #id cited in a .tsc or
// .tscd file, or as `#id` in markdown, must be defined exactly once.
//
// Run: node tools/vscode-tsc/check-refs.js [repo root]
// The root defaults to the repo this file sits in. Exits 1 on any issue.

const path = require("path");
const { checkRefs, readRepo } = require("./refs");

const root = path.resolve(process.argv[2] || path.join(__dirname, "..", ".."));
const files = readRepo(root);
const issues = checkRefs(files);
for (const i of issues) console.log(`${i.path}:${i.line + 1}: ${i.message}`);
console.log(issues.length ? `${issues.length} issue(s) in ${files.length} files` : `no issues in ${files.length} files`);
process.exit(issues.length ? 1 : 0);
