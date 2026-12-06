const vscode = require("vscode");
const { checkWhitespace, fixAll } = require("./whitespace");
const { checkLints } = require("./lints");
const { scan, fileKind, lineStarts, definitionText, checkRefs, isName } = require("./refs");
const { scanDefines, mods, nameAt, callAt, pickDefine, signatureLabel, defineCode, paramDoc } = require("./defines");

// Programs (.tsc) and spec documents (.tscd) get the same features, except
// that grammar notation and stated outcomes are skipped in .tscd only.
const LANGUAGES = ["tsc", "tscd"];
const isTsc = (doc) => LANGUAGES.includes(doc.languageId);
const checkOptions = (doc) => ({ spec: doc.languageId === "tscd" });

// A line starting with two or more semicolons is a header (spec #header_levels), except
// ;;: and ;;!, which are ordinary comments (spec #doc_comment_syntax, #lint_command_syntax).
// A header with N semicolons runs until the next header with N or more
// semicolons, so ;; ends at the next ;; or ;;;, and ;;; contains its ;; sections.
const HEADER = /^\s*(;{2,})(?![:!])/;

function headerRanges(doc) {
  const ranges = [];
  const open = []; // { line, level }, levels strictly decreasing
  let lastContent = -1;

  const close = (header, endLine) => {
    if (endLine > header.line) {
      ranges.push(new vscode.FoldingRange(header.line, endLine, vscode.FoldingRangeKind.Region));
    }
  };

  for (let i = 0; i < doc.lineCount; i++) {
    const text = doc.lineAt(i).text;
    const m = HEADER.exec(text);
    if (m) {
      const level = m[1].length;
      while (open.length && open[open.length - 1].level <= level) close(open.pop(), lastContent);
      open.push({ line: i, level });
    }
    if (text.trim() !== "") lastContent = i;
  }
  while (open.length) close(open.pop(), lastContent);
  return ranges;
}

// Multi-line (), [], {} forms, skipping strings and comments.
function bracketRanges(doc) {
  const ends = new Map(); // start line -> end line, outermost form wins
  const stack = [];
  const CLOSE = { ")": "(", "]": "[", "}": "{" };
  let quote = null; // ' " or ` while inside a string

  for (let i = 0; i < doc.lineCount; i++) {
    const text = doc.lineAt(i).text;
    for (let j = 0; j < text.length; j++) {
      const c = text[j];
      if (quote) {
        if (c === "\\") j++;
        else if (c === quote) quote = null;
        continue;
      }
      if (c === ";") break;
      if (c === "'" || c === '"' || c === "`") quote = c;
      else if (c === "(" || c === "[" || c === "{") stack.push({ c, line: i });
      else if (CLOSE[c]) {
        while (stack.length && stack[stack.length - 1].c !== CLOSE[c]) stack.pop();
        const start = stack.pop();
        if (start && i > start.line) ends.set(start.line, i);
      }
    }
  }
  return [...ends].map(([start, end]) => new vscode.FoldingRange(start, end));
}

// ---- whitespace (spec #tokens and #layout) -----------------------------------------

const SOURCE = "tsc whitespace";
const LINT_SOURCE = "tsc lint";
const FIX_ALL = vscode.CodeActionKind.SourceFixAll.append("tsc");

const toRange = (doc, start, end) => new vscode.Range(doc.positionAt(start), doc.positionAt(end));
const wholeDocument = (doc) => toRange(doc, 0, doc.getText().length);
const whitespaceEnabled = (doc) => vscode.workspace.getConfiguration("tsc", doc).get("whitespace.enable", true);
const lintsEnabled = (doc) => vscode.workspace.getConfiguration("tsc", doc).get("lints.enable", true);

function toDiagnostic(doc, issue, source) {
  const d = new vscode.Diagnostic(
    toRange(doc, issue.start, issue.end),
    issue.message,
    issue.severity === "error" ? vscode.DiagnosticSeverity.Error : vscode.DiagnosticSeverity.Warning
  );
  d.source = source;
  if (issue.lint) d.code = issue.lint;
  return d;
}

function updateDiagnostics(collection, doc) {
  if (!isTsc(doc)) return;
  const text = doc.getText();
  const diagnostics = [
    ...(whitespaceEnabled(doc) ? checkWhitespace(text, checkOptions(doc)).map((issue) => toDiagnostic(doc, issue, SOURCE)) : []),
    ...(lintsEnabled(doc) ? checkLints(text, checkOptions(doc)).map((issue) => toDiagnostic(doc, issue, LINT_SOURCE)) : []),
  ];
  collection.set(doc.uri, diagnostics);
}

function fixAllEdit(doc) {
  const text = doc.getText();
  const fixed = fixAll(text, checkOptions(doc));
  if (fixed === text) return null;
  const edit = new vscode.WorkspaceEdit();
  edit.replace(doc.uri, wholeDocument(doc), fixed);
  return edit;
}

// A quick fix for each whitespace diagnostic under the cursor, plus one that
// fixes the whole file. The fix-all action is also offered as
// source.fixAll.tsc, so "editor.codeActionsOnSave" can run it.
const codeActions = {
  provideCodeActions(doc, range, context) {
    if (!whitespaceEnabled(doc)) return [];
    const actions = [];
    const wantsFixAll = context.only && FIX_ALL.intersects(context.only);
    if (wantsFixAll) {
      const edit = fixAllEdit(doc);
      if (edit) {
        const action = new vscode.CodeAction("Fix all whitespace", FIX_ALL);
        action.edit = edit;
        actions.push(action);
      }
      return actions;
    }

    const mine = context.diagnostics.filter((d) => d.source === SOURCE);
    if (!mine.length) return actions;
    const issues = checkWhitespace(doc.getText(), checkOptions(doc));
    for (const d of mine) {
      const issue = issues.find((i) => i.message === d.message && toRange(doc, i.start, i.end).isEqual(d.range));
      if (!issue) continue;
      const edit = new vscode.WorkspaceEdit();
      for (const e of issue.edits) edit.replace(doc.uri, toRange(doc, e.start, e.end), e.text);
      const title = issue.message.replace(/ \(#[a-z][a-z0-9_]*(?:, #[a-z][a-z0-9_]*)*\)$/, "");
      const action = new vscode.CodeAction(title[0].toUpperCase() + title.slice(1), vscode.CodeActionKind.QuickFix);
      action.edit = edit;
      action.diagnostics = [d];
      action.isPreferred = true;
      actions.push(action);
    }
    if (issues.length > 1) {
      const edit = fixAllEdit(doc);
      if (edit) {
        const action = new vscode.CodeAction("Fix all whitespace in this file", vscode.CodeActionKind.QuickFix);
        action.edit = edit;
        action.diagnostics = mine;
        actions.push(action);
      }
    }
    return actions;
  },
};

// ---- named ids (refs.js) ---------------------------------------------------

// Every .tsc, .tscd and .md file of the workspace, scanned for #id
// definitions and references. An open document's text wins over the disk.
class RefIndex {
  constructor() {
    this.files = new Map(); // uri string -> { uri, kind, text, defs, refs, version }
  }

  set(uri, text, version) {
    const kind = fileKind(uri.path);
    if (!kind || uri.scheme !== "file") return; // not git: or other copies
    const old = this.files.get(uri.toString());
    if (old && old.text === text) return;
    this.files.set(uri.toString(), { uri, kind, text, version, starts: null, ...scan(text, kind) });
  }

  delete(uri) {
    this.files.delete(uri.toString());
  }

  get(doc) {
    this.set(doc.uri, doc.getText());
    return this.files.get(doc.uri.toString());
  }

  position(file, offset) {
    if (!file.starts) file.starts = lineStarts(file.text);
    let lo = 0, hi = file.starts.length - 1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (file.starts[mid] <= offset) lo = mid;
      else hi = mid - 1;
    }
    return new vscode.Position(lo, offset - file.starts[lo]);
  }

  range(file, item, skipHash = false) {
    return new vscode.Range(this.position(file, item.start + (skipHash ? 1 : 0)), this.position(file, item.end));
  }

  location(file, item) {
    return new vscode.Location(file.uri, this.range(file, item));
  }

  // The definition or reference under the cursor.
  at(doc, pos) {
    const file = this.get(doc);
    if (!file) return null;
    const offset = doc.offsetAt(pos);
    const hit = [...file.defs, ...file.refs].find((x) => x.start <= offset && offset <= x.end);
    return hit ? { file, item: hit, id: hit.id } : null;
  }

  // [{ file, item }] of every definition (and reference) of an id.
  uses(id, { defs = true, refs = true } = {}) {
    const out = [];
    for (const file of this.files.values()) {
      if (defs) for (const item of file.defs) if (item.id === id) out.push({ file, item, def: true });
      if (refs) for (const item of file.refs) if (item.id === id) out.push({ file, item, def: false });
    }
    return out;
  }
}

async function loadIndex(index) {
  const uris = await vscode.workspace.findFiles("**/*.{tsc,tscd,md}", "**/{node_modules,.git}/**");
  const open = new Set(vscode.workspace.textDocuments.map((d) => d.uri.toString()));
  await Promise.all(uris.filter((u) => !open.has(u.toString())).map((u) => readIntoIndex(index, u)));
  vscode.workspace.textDocuments.forEach((d) => index.set(d.uri, d.getText()));
}

async function readIntoIndex(index, uri) {
  try {
    const bytes = await vscode.workspace.fs.readFile(uri);
    index.set(uri, new TextDecoder("utf-8").decode(bytes));
  } catch {
    index.delete(uri);
  }
}

// Unknown and duplicate ids, for every indexed file, open or not.
function updateRefDiagnostics(index, collection) {
  const byPath = new Map();
  const files = [...index.files.values()].map((f) => {
    const p = vscode.workspace.asRelativePath(f.uri);
    byPath.set(p, f);
    return { path: p, text: f.text };
  });
  const perFile = new Map();
  for (const issue of checkRefs(files)) {
    const file = byPath.get(issue.path);
    const d = new vscode.Diagnostic(index.range(file, issue), issue.message, vscode.DiagnosticSeverity.Error);
    d.source = "tsc refs";
    const key = file.uri.toString();
    if (!perFile.has(key)) perFile.set(key, { uri: file.uri, list: [] });
    perFile.get(key).list.push(d);
  }
  collection.clear();
  for (const { uri, list } of perFile.values()) collection.set(uri, list);
}

function refProviders(index) {
  const definition = {
    provideDefinition(doc, pos) {
      const hit = index.at(doc, pos);
      return hit ? index.uses(hit.id, { refs: false }).map(({ file, item }) => index.location(file, item)) : null;
    },
  };

  const hover = {
    provideHover(doc, pos) {
      const hit = index.at(doc, pos);
      if (!hit) return null;
      const defs = index.uses(hit.id, { refs: false });
      const md = new vscode.MarkdownString();
      if (!defs.length) md.appendText(`#${hit.id} names no header or rule`);
      else {
        const { file, item } = defs[0];
        md.appendCodeblock(definitionText(file.text, item), "tscd");
        md.appendMarkdown(`\n${vscode.workspace.asRelativePath(file.uri)}:${item.line + 1}`);
        if (defs.length > 1) md.appendMarkdown(` (defined ${defs.length} times)`);
      }
      return new vscode.Hover(md, index.range(hit.file, hit.item));
    },
  };

  const references = {
    provideReferences(doc, pos, context) {
      const hit = index.at(doc, pos);
      if (!hit) return null;
      return index.uses(hit.id, { defs: context.includeDeclaration }).map(({ file, item }) => index.location(file, item));
    },
  };

  const rename = {
    prepareRename(doc, pos) {
      const hit = index.at(doc, pos);
      if (!hit) throw new Error("Put the cursor on a #id to rename it.");
      return { range: index.range(hit.file, hit.item, true), placeholder: hit.id };
    },
    provideRenameEdits(doc, pos, newName) {
      const hit = index.at(doc, pos);
      if (!hit) return null;
      const name = newName.replace(/^#/, "");
      if (!isName(name)) throw new Error(`#${name} is not snake_case (a lowercase letter, then lowercase letters, digits and _)`);
      if (name !== hit.id && index.uses(name, { refs: false }).length) throw new Error(`#${name} is already defined`);
      const edit = new vscode.WorkspaceEdit();
      for (const { file, item } of index.uses(hit.id)) edit.replace(file.uri, index.range(file, item, true), name);
      return edit;
    },
  };

  const symbols = {
    provideWorkspaceSymbols(query) {
      const q = query.replace(/^#/, "").toLowerCase();
      const matches = (id) => {
        let i = 0;
        for (const c of id) if (c === q[i]) i++;
        return i === q.length;
      };
      const out = [];
      for (const file of index.files.values()) {
        for (const item of file.defs) {
          if (!matches(item.id)) continue;
          const kind = item.kind === "header" ? vscode.SymbolKind.Namespace : vscode.SymbolKind.Key;
          out.push(new vscode.SymbolInformation(`#${item.id}`, kind, vscode.workspace.asRelativePath(file.uri), index.location(file, item)));
        }
      }
      return out;
    },
  };

  return [
    vscode.languages.registerDefinitionProvider(LANGUAGES, definition),
    vscode.languages.registerHoverProvider(LANGUAGES, hover),
    vscode.languages.registerReferenceProvider(LANGUAGES, references),
    vscode.languages.registerRenameProvider(LANGUAGES, rename),
    vscode.languages.registerWorkspaceSymbolProvider(symbols),
  ];
}

// ---- defines (defines.js) --------------------------------------------------

// The defines of a document, kept with its entry in the index.
function definesOf(index, doc) {
  const file = index.get(doc);
  if (!file) return scanDefines(doc.getText());
  if (!file.defines) file.defines = scanDefines(file.text);
  return file.defines;
}

// The define a name at offset names: a bare name is one of its own file's
// (#prefix_qualified_access brings nothing in bare), prefix::name one of the
// module the file's mod form binds to prefix (#mod).
function resolveDefine(index, doc, name, offset) {
  const cut = name.lastIndexOf("::");
  if (cut < 0) {
    const def = pickDefine(definesOf(index, doc).filter((d) => d.name === name), offset);
    return def ? { def, uri: doc.uri, text: doc.getText() } : null;
  }
  const prefix = name.slice(0, cut), bare = name.slice(cut + 2);
  const mod = mods(doc.getText()).find((m) => m.prefix === prefix);
  if (!mod) return null;
  const tail = "/" + mod.path.replace(/::/g, "/") + ".tsc";
  const shared = (a, b) => {
    let i = 0;
    while (i < a.length && a[i] === b[i]) i++;
    return i;
  };
  // The module's file: of those with its path, the one nearest this file.
  const candidates = [...index.files.values()].filter((f) => f.kind === "tsc" && f.uri.path.endsWith(tail));
  candidates.sort((a, b) => shared(b.uri.path, doc.uri.path) - shared(a.uri.path, doc.uri.path));
  for (const file of candidates) {
    if (!file.defines) file.defines = scanDefines(file.text);
    const def = file.defines.find((d) => d.name === bare);
    if (def) return { def, uri: file.uri, text: file.text };
  }
  return null;
}

// Doc text is plain text with `code spans` (#code_spans): escape the rest.
const docText = (s) => s.split(/(`[^`]*`)/).map((part, i) => (i % 2 ? part : part.replace(/[\\*_{}[\]<>#|~!]/g, "\\$&"))).join("");

function defineMarkdown(def, where) {
  const md = new vscode.MarkdownString();
  md.appendCodeblock(defineCode(def), "tsc");
  const doc = def.doc;
  if (doc) {
    if (doc.summary) md.appendMarkdown(docText(doc.summary) + "\n\n");
    const lines = [];
    for (const e of doc.entries) {
      if (e.word === "example") continue;
      const names = e.names.map((n) => `\`${n}\``).join(" ");
      lines.push(`*${e.word}*${names ? " " + names : ""} — ${docText(e.text)}`);
    }
    if (lines.length) md.appendMarkdown(lines.join("  \n") + "\n\n");
    for (const e of doc.entries) {
      if (e.word !== "example" || !e.text) continue;
      md.appendMarkdown(`*example${e.names.length ? " " + e.names.join(" ") : ""}:*\n`);
      md.appendCodeblock(e.text, "tsc");
    }
  }
  if (where) md.appendMarkdown(`\n${where}`);
  return md;
}

function defineProviders(index) {
  const hover = {
    provideHover(doc, pos) {
      const text = doc.getText();
      const at = nameAt(text, doc.offsetAt(pos));
      if (!at) return null;
      const found = resolveDefine(index, doc, at.name, at.start);
      if (!found) return null;
      const line = found.def.line + 1;
      const where = found.uri.toString() === doc.uri.toString() ? `line ${line}` : `${vscode.workspace.asRelativePath(found.uri)}:${line}`;
      return new vscode.Hover(defineMarkdown(found.def, where), toRange(doc, at.start, at.end));
    },
  };

  const signatures = {
    provideSignatureHelp(doc, pos) {
      const offset = doc.offsetAt(pos);
      const call = callAt(doc.getText(), offset);
      if (!call) return null;
      const found = resolveDefine(index, doc, call.head, call.headStart);
      if (!found || !found.def.fn) return null;
      const { def } = found;
      const { label, ranges } = signatureLabel(def);
      const info = new vscode.SignatureInformation(label);
      if (def.doc && def.doc.summary) info.documentation = new vscode.MarkdownString(docText(def.doc.summary));
      info.parameters = def.fn.params.map((p, i) => {
        const entry = paramDoc(def, i);
        const md = new vscode.MarkdownString();
        if (entry && entry.param) md.appendMarkdown(docText(entry.param));
        if (entry && entry.default) md.appendMarkdown(`${entry.param ? "  \n" : ""}*default* — ${docText(entry.default)}`);
        else if (p.default !== null) md.appendMarkdown(`${entry && entry.param ? "  \n" : ""}*default* — \`${p.default}\``);
        return new vscode.ParameterInformation(ranges[i], md);
      });
      // A positional argument takes the parameters before @ in order; a
      // binding name = value takes its parameter (#named_arguments).
      let active = -1;
      if (call.named !== null) active = def.fn.params.findIndex((p) => p.name === call.named);
      else if (call.positional < def.fn.params.length && !def.fn.params[call.positional].named) active = call.positional;
      info.activeParameter = active;
      const help = new vscode.SignatureHelp();
      help.signatures = [info];
      help.activeSignature = 0;
      help.activeParameter = active;
      return help;
    },
  };

  return [
    vscode.languages.registerHoverProvider(LANGUAGES, hover),
    vscode.languages.registerSignatureHelpProvider(LANGUAGES, signatures, { triggerCharacters: [" ", "("], retriggerCharacters: [")", "="] }),
  ];
}

function activateRefs(context) {
  const index = new RefIndex();
  const collection = vscode.languages.createDiagnosticCollection("tsc refs");
  let timer = null;
  const refresh = () => {
    clearTimeout(timer);
    timer = setTimeout(() => updateRefDiagnostics(index, collection), 300);
  };
  const isOpen = (uri) => vscode.workspace.textDocuments.some((d) => d.uri.toString() === uri.toString());
  const watcher = vscode.workspace.createFileSystemWatcher("**/*.{tsc,tscd,md}");
  const reread = async (uri) => {
    if (isOpen(uri)) return;
    await readIntoIndex(index, uri);
    refresh();
  };

  context.subscriptions.push(
    collection,
    watcher,
    watcher.onDidCreate(reread),
    watcher.onDidChange(reread),
    watcher.onDidDelete((uri) => {
      index.delete(uri);
      refresh();
    }),
    vscode.workspace.onDidOpenTextDocument((doc) => {
      index.set(doc.uri, doc.getText());
      refresh();
    }),
    vscode.workspace.onDidChangeTextDocument((e) => {
      index.set(e.document.uri, e.document.getText());
      refresh();
    }),
    // A closed document may have been left unsaved: read the disk again.
    vscode.workspace.onDidCloseTextDocument((doc) => {
      if (fileKind(doc.uri.path)) reread(doc.uri);
    }),
    ...refProviders(index),
    ...defineProviders(index)
  );
  loadIndex(index).then(refresh);
}

function activate(context) {
  activateRefs(context);

  context.subscriptions.push(
    vscode.languages.registerFoldingRangeProvider(LANGUAGES, {
      provideFoldingRanges(doc) {
        return [...headerRanges(doc), ...bracketRanges(doc)];
      },
    })
  );

  const collection = vscode.languages.createDiagnosticCollection("tsc");
  const pending = new Map(); // uri -> timer, so typing is not re-checked on every key
  const schedule = (doc) => {
    const key = doc.uri.toString();
    clearTimeout(pending.get(key));
    pending.set(key, setTimeout(() => {
      pending.delete(key);
      updateDiagnostics(collection, doc);
    }, 250));
  };

  context.subscriptions.push(
    collection,
    vscode.workspace.onDidOpenTextDocument((doc) => updateDiagnostics(collection, doc)),
    vscode.workspace.onDidChangeTextDocument((e) => schedule(e.document)),
    vscode.workspace.onDidCloseTextDocument((doc) => collection.delete(doc.uri)),
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (e.affectsConfiguration("tsc.whitespace") || e.affectsConfiguration("tsc.lints")) vscode.workspace.textDocuments.forEach((doc) => updateDiagnostics(collection, doc));
    }),
    vscode.languages.registerCodeActionsProvider(LANGUAGES, codeActions, {
      providedCodeActionKinds: [vscode.CodeActionKind.QuickFix, FIX_ALL],
    }),
    vscode.commands.registerCommand("tsc.fixAllWhitespace", async () => {
      const editor = vscode.window.activeTextEditor;
      if (!editor || !isTsc(editor.document)) {
        vscode.window.showWarningMessage("Open a .tsc or .tscd file to fix its whitespace.");
        return;
      }
      const edit = fixAllEdit(editor.document);
      if (!edit) {
        vscode.window.setStatusBarMessage("tsc: no whitespace to fix", 3000);
        return;
      }
      await vscode.workspace.applyEdit(edit);
    }),
    vscode.languages.registerDocumentFormattingEditProvider(LANGUAGES, {
      provideDocumentFormattingEdits(doc) {
        const text = doc.getText();
        const fixed = fixAll(text, checkOptions(doc));
        return fixed === text ? [] : [vscode.TextEdit.replace(wholeDocument(doc), fixed)];
      },
    })
  );
  vscode.workspace.textDocuments.forEach((doc) => updateDiagnostics(collection, doc));
}

function deactivate() {}

module.exports = { activate, deactivate };
