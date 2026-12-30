#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, '..');
const writeMode = process.argv.includes('--write');

const IPC_START = '<!-- IPC_COMMANDS:START -->';
const IPC_END = '<!-- IPC_COMMANDS:END -->';
const PATH_CHECK_DOCS = ['AGENTS.md', 'CODEMAP.md', 'docs/SPEC.md'];
const PATH_PREFIXES = [
  'src/',
  'src-tauri/',
  'scripts/',
  'tests/',
  'docs/',
  '.github/',
  '.agents/',
];
const IGNORED_PATH_PREFIXES = ['tools/', 'release/', 'extra_animation_fixes/'];

const errors = [];

function readText(relPath) {
  return fs.readFileSync(path.join(repoRoot, relPath), 'utf8');
}

function writeText(relPath, content) {
  fs.writeFileSync(path.join(repoRoot, relPath), content, 'utf8');
}

function checkVersionParity() {
  const pkg = JSON.parse(readText('package.json'));
  const tauri = JSON.parse(readText('src-tauri/tauri.conf.json'));
  const cargoRaw = readText('src-tauri/Cargo.toml');
  const cargoMatch = cargoRaw.match(/^version\s*=\s*"([^"]+)"/m);
  const versions = {
    'package.json': pkg.version,
    'src-tauri/tauri.conf.json': tauri.version,
    'src-tauri/Cargo.toml': cargoMatch ? cargoMatch[1] : null,
  };

  if (fs.existsSync(path.join(repoRoot, 'package-lock.json'))) {
    const lock = JSON.parse(readText('package-lock.json'));
    versions['package-lock.json'] = lock.version;
    if (lock.packages && lock.packages['']) {
      versions['package-lock.json (packages[""])'] = lock.packages[''].version;
    }
  }

  const unique = [...new Set(Object.values(versions))];
  if (unique.length !== 1 || !unique[0]) {
    const details = Object.entries(versions)
      .map(([k, v]) => `  - ${k}: ${v ?? '<missing>'}`)
      .join('\n');
    errors.push(`Manifest version mismatch:\n${details}`);
  }
}

function extractIpcCommands() {
  const libRs = readText('src-tauri/src/lib.rs');
  const blockMatch = libRs.match(/tauri::generate_handler!\s*\[([\s\S]*?)\]/);
  if (!blockMatch) {
    errors.push('Could not find tauri::generate_handler![...] in src-tauri/src/lib.rs');
    return [];
  }

  const cmds = [];
  for (const rawLine of blockMatch[1].split(/\r?\n/)) {
    const line = rawLine.replace(/\/\/.*$/, '').trim();
    if (!line) continue;
    for (const part of line.split(',')) {
      const token = part.trim();
      if (!token) continue;
      const fnName = token.includes('::') ? token.split('::').pop() : token;
      if (/^[a-zA-Z0-9_]+$/.test(fnName)) {
        cmds.push(fnName);
      }
    }
  }

  return [...new Set(cmds)].sort((a, b) => a.localeCompare(b));
}

function syncIpcBlock(commands) {
  const codemapPath = 'CODEMAP.md';
  const raw = readText(codemapPath);
  const startIdx = raw.indexOf(IPC_START);
  const endIdx = raw.indexOf(IPC_END);
  if (startIdx === -1 || endIdx === -1 || endIdx <= startIdx) {
    errors.push(
      `Missing ${IPC_START} ... ${IPC_END} markers in ${codemapPath}`
    );
    return;
  }

  const newline = raw.includes('\r\n') ? '\r\n' : '\n';
  const generatedLines = [
    IPC_START,
    `<!-- Auto-generated from src-tauri/src/lib.rs by scripts/check-docs.mjs (${commands.length} commands) -->`,
    commands.map((c) => `\`${c}\``).join(', '),
    IPC_END,
  ].join(newline);

  const currentBlock = raw.slice(startIdx, endIdx + IPC_END.length);
  if (currentBlock === generatedLines) return;

  if (writeMode) {
    const updated =
      raw.slice(0, startIdx) + generatedLines + raw.slice(endIdx + IPC_END.length);
    writeText(codemapPath, updated);
    console.log(`Updated IPC commands block in ${codemapPath} (${commands.length} commands).`);
  } else {
    errors.push(
      `${codemapPath} IPC commands block is out of sync with src-tauri/src/lib.rs. Run: npm run check:docs:write`
    );
  }
}

function expandBraces(pattern) {
  const match = pattern.match(/\{([^{}]+)\}/);
  if (!match) return [pattern];
  const prefix = pattern.slice(0, match.index);
  const suffix = pattern.slice(match.index + match[0].length);
  return match[1]
    .split(',')
    .map((item) => item.trim())
    .flatMap((item) => expandBraces(prefix + item + suffix));
}

function checkDocPaths() {
  for (const docPath of PATH_CHECK_DOCS) {
    if (!fs.existsSync(path.join(repoRoot, docPath))) {
      errors.push(`Expected doc file missing: ${docPath}`);
      continue;
    }

    const content = readText(docPath);
    const matches = content.matchAll(/`([^`\r\n]+)`/g);
    const checked = new Set();

    for (const m of matches) {
      let token = m[1].trim().replace(/^\.\//, '');
      // Strip trailing punctuation like line anchors or prose colons
      token = token.replace(/#L\d+(?:-L?\d+)?$/, '').replace(/:\d+$/, '');
      if (!PATH_PREFIXES.some((p) => token.startsWith(p))) continue;
      if (IGNORED_PATH_PREFIXES.some((p) => token.startsWith(p))) continue;
      if (token.includes('*') || token.includes('<') || token.includes(' ')) continue;
      if (token.includes('...')) continue;
      if (token.includes('::')) continue;

      for (const expanded of expandBraces(token)) {
        if (checked.has(expanded)) continue;
        checked.add(expanded);
        const fullPath = path.join(repoRoot, expanded);
        if (!fs.existsSync(fullPath)) {
          errors.push(`${docPath} references missing path: ${expanded}`);
        }
      }
    }
  }
}

function checkNpmScriptsInDocs() {
  const pkg = JSON.parse(readText('package.json'));
  const scripts = new Set(Object.keys(pkg.scripts || {}));
  for (const docPath of PATH_CHECK_DOCS) {
    if (!fs.existsSync(path.join(repoRoot, docPath))) continue;
    const content = readText(docPath);
    for (const m of content.matchAll(/npm run ([a-zA-Z0-9:_-]+)/g)) {
      const name = m[1];
      if (!scripts.has(name)) {
        errors.push(`${docPath} references missing npm script: npm run ${name}`);
      }
    }
  }
}

checkVersionParity();
const ipcCommands = extractIpcCommands();
if (ipcCommands.length > 0) {
  syncIpcBlock(ipcCommands);
}
checkDocPaths();
checkNpmScriptsInDocs();

if (errors.length > 0) {
  console.error('Doc check failed:\n');
  for (const err of errors) {
    console.error(`- ${err}`);
  }
  process.exit(1);
}

console.log(`Doc check passed (${ipcCommands.length} IPC commands synced, versions aligned, paths verified).`);
