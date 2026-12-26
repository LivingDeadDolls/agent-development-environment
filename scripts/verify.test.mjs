// 試験用のアプリを起動せずに、通しの試験の準備と絞り込みを確かめる。
import assert from 'node:assert/strict';
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { pathToFileURL } from 'node:url';

function place(t) {
  const root = realpathSync(mkdtempSync(join(tmpdir(), 'repo +(sample) [1] ')));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  mkdirSync(join(root, 'scripts/e2e'), { recursive: true });
  for (const file of ['verify.sh', 'e2e/app.mjs', 'e2e/e2e.test.mjs', 'e2e/update.mjs']) {
    copyFileSync(join(import.meta.dirname, file), join(root, 'scripts', file));
  }
  return root;
}

test('空白や記号のある作業場所でも、偽のコマンドが動き、起動したアプリの番号を取れる', { skip: process.platform !== 'darwin' }, async (t) => {
  const cwd = place(t);
  const { work, home, prepare, bundle } = await import(pathToFileURL(join(cwd, 'scripts/e2e/app.mjs')));
  prepare();
  const run = (program, ...args) => execFileSync(program, args, { cwd, env: { HOME: home, PATH: '/usr/bin:/bin' }, encoding: 'utf8' }).trim();
  assert.equal(run(join(home, 'bin/claude'), '--version'), '1');
  assert.ok(JSON.parse(run(join(home, 'bin/codex'), 'debug')).models.length);
  const app = join(work, 'build/release/bundle/macos/Demo App.app');
  mkdirSync(app, { recursive: true });
  assert.equal(bundle(), app);
  const child = spawn('/bin/sleep', ['30'], { argv0: join(app, 'Contents/MacOS/demo') });
  t.after(() => child.kill());
  await once(child, 'spawn');
  assert.equal(run('/bin/bash', 'scripts/verify.sh', 'launched'), String(child.pid));
});

test('試験名に一致するものが無いときは失敗し、アプリの準備を始めない', (t) => {
  const cwd = place(t);
  const env = { E2E_ONLY: '^no-such-test$' };
  const args = ['--test', '--test-reporter=spec', `--test-name-pattern=${env.E2E_ONLY}`, 'scripts/e2e/e2e.test.mjs'];
  const result = spawnSync(process.execPath, args, { cwd, env, encoding: 'utf8' });
  assert.equal(result.status, 1);
  assert.match(result.stdout + result.stderr, /E2E_ONLY に一致する試験がありません/);
  assert.equal(existsSync(join(cwd, 'target/verify/home')), false);
});
