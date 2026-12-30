import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { build } from 'esbuild';

const root = path.resolve(import.meta.dirname, '..');
const testsDir = path.join(root, 'tests');
const outDir = fs.mkdtempSync(path.join(os.tmpdir(), 'tf2vm-tests-'));

try {
  const testFiles = fs
    .readdirSync(testsDir)
    .filter((name) => name.endsWith('.test.ts'))
    .sort()
    .map((name) => path.join(testsDir, name));

  if (testFiles.length === 0) {
    console.error('No test files found in tests/.');
    process.exit(1);
  }

  const outFiles = [];
  for (const file of testFiles) {
    const outFile = path.join(outDir, path.basename(file).replace(/\.ts$/, '.mjs'));
    await build({
      entryPoints: [file],
      outfile: outFile,
      bundle: true,
      platform: 'node',
      format: 'esm',
      target: 'node22',
      logLevel: 'silent',
    });
    outFiles.push(outFile);
  }

  execFileSync(process.execPath, ['--test', ...outFiles], { stdio: 'inherit' });
} finally {
  fs.rmSync(outDir, { recursive: true, force: true });
}
