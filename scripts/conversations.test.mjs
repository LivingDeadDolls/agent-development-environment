// 中のタブには入力せず、付属のプラグインが CLI に何を頼んだかを見る。
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

function setup(t, plugin) {
  const home = mkdtempSync(join(tmpdir(), 'conversations-'));
  t.after(() => rmSync(home, { recursive: true, force: true }));
  const cli = join(home, 'cli');
  const calls = join(home, 'calls');
  mkdirSync(join(home, 'tabs'));
  writeFileSync(cli, `#!/bin/sh
printf '%s %s\\n' "$TASK_ID" "$*" >> "$HOME/calls"
case "$1 $2" in
  "tab list") printf '%s\\n' "$TABS" ;;
  "tab open") echo '2.8' ;;
  "quote "*) shift; printf '%s\\n' "$*" ;;
esac
`, { mode: 0o755 });
  const env = {
    HOME: home, PATH: '/usr/bin:/bin', TASK_CLI: cli, TASK_PLUGIN_DATA: home, TASK_LANGUAGE: 'en',
    TASK_ID: '2', TASK_TAB: '2.1', PLUGIN_COMMAND: '', PLUGIN_ACCOUNTS: '', PLUGIN_CONFIG_DIR: '',
    PLUGIN_ARGS: '', PLUGIN_MODEL: '', PLUGIN_EFFORT: '', PLUGIN_PERMISSION_MODE: '',
    PLUGIN_SANDBOX: '', PLUGIN_APPROVAL: '', PLUGIN_REVIEWER: '', PLUGIN_REMEMBER: 'false', PLUGIN_ACCOUNT_SETTINGS: 'separate', PLUGIN_SESSION_INFO: 'false',
  };
  function run(script, ...args) {
    writeFileSync(calls, '');
    const result = spawnSync(join('plugins', plugin, script), args, { env, encoding: 'utf8', timeout: 5000 });
    assert.ifError(result.error);
    return { ...result, calls: readFileSync(calls, 'utf8') };
  }
  const remember = (tab) => writeFileSync(join(home, 'tabs', tab), 'conversation\n/work\n\n42\n');
  return { env, run, remember };
}

test('直接起動した会話を覚えるときも、-- で始まるアカウント名をそのまま表示する', (t) => {
  const { env, run } = setup(t, 'claude');
  env.PLUGIN_ACCOUNTS = '--work=~/work';
  env.TABS = '2.1\ttrue\tclaude\t';
  const result = run('remember.sh', 'session', '/folder', join(env.HOME, 'work'));
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.calls, /^2 tab label 2\.1 -- --work$/m);
});

for (const plugin of ['claude', 'codex']) {
  test(`${plugin} は -- で始まるアカウント名をタブのラベルとして渡す`, (t) => {
    const { env } = setup(t, plugin);
    env.PLUGIN_ACCOUNTS = '--json=~/work';
    env.PLUGIN_CONFIG_DIR = '~/work';
    env.TABS = `2.8\ttrue\t${plugin}\t`;
    // open.sh が裏で始めたラベルの更新も待つ。
    const result = spawnSync('/bin/sh', ['-c', '. "$0"; wait', join('plugins', plugin, 'open.sh')], { env, encoding: 'utf8', timeout: 5000 });
    assert.ifError(result.error);
    assert.equal(result.status, 0, result.stderr);
    assert.match(readFileSync(join(env.HOME, 'calls'), 'utf8'), /^2 tab label 2\.8 -- --json$/m);
  });

  test(`${plugin} は読めないタブ番号で分岐を頼み直さず、別タスクの正しい番号ならそのタスクに頼む`, (t) => {
    const { run } = setup(t, plugin);
    for (const tab of ['bad', '3.bad', '2.1.3', '3', '03.1', '9223372036854775808.1', '']) {
      const result = run('fork.sh', tab);
      assert.equal(result.status, 1, tab);
      assert.match(result.stderr, /tab number/);
      assert.equal(result.calls, '', tab);
    }
    const result = run('fork.sh', '3.10', 'do it');
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.calls, `3 ${plugin} fork 3.10 do it\n`);
  });
}

test('codex の入力欄の下は、モデルと会話の ID にする。自分で決めてあれば、変えない', (t) => {
  const { env, run } = setup(t, 'codex');
  const settings = join(env.HOME, '.codex');
  mkdirSync(settings);
  const asked = (toml) => {
    writeFileSync(join(settings, 'config.toml'), toml);
    const { status, stderr, calls } = run('open.sh');
    assert.equal(status, 0, stderr);
    return calls.includes('-c tui.status_line=["model-with-reasoning","thread-id"]');
  };
  assert.deepEqual(['[tui]\nterminal_title = ["app-name"]\n', '[tui]\nstatus_line = ["model"]\n', 'tui.status_line = []\n', '# status_line = 1\n'].map(asked), [true, false, false, true]);
});
