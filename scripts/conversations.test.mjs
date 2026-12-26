// 中のタブには入力せず、付属のプラグインが CLI に何を頼んだかを見る。
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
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
  "tab send") [ "$REFUSE" != yes ] ;;
  "${plugin} reopen") PLUGIN_MODEL="task-$TASK_ID" exec "$REOPEN" "$3" ;;
  "quote "*) shift; printf '%s\\n' "$*" ;;
esac
`, { mode: 0o755 });
  const env = {
    HOME: home, PATH: '/usr/bin:/bin', TASK_CLI: cli, TASK_PLUGIN_DATA: home, TASK_LANGUAGE: 'en',
    REOPEN: resolve('plugins', plugin, 'reopen.sh'),
    TASK_ID: '2', TASK_TAB: '2.1', PLUGIN_COMMAND: '', PLUGIN_ACCOUNTS: '', PLUGIN_CONFIG_DIR: '',
    PLUGIN_ARGS: '', PLUGIN_MODEL: '', PLUGIN_EFFORT: '', PLUGIN_PERMISSION_MODE: '',
    PLUGIN_SANDBOX: '', PLUGIN_APPROVAL: '', PLUGIN_REVIEWER: '', PLUGIN_REMEMBER: 'false',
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
  const result = run('remember.sh', 'session', '/folder', join(env.HOME, 'work'));
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.calls, '2 tab label 2.1 -- --work\n');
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

  test(`${plugin} は番号指定でも一括でも、別のコマンドが動いているタブには再開の文字を送らない`, (t) => {
    const { env, run, remember } = setup(t, plugin);
    remember('3.10');
    env.TABS = '3.1\ttrue\t\t\n3.10\tfalse\tbusy\t';
    for (const args of [['3.10'], []]) {
      const result = run('reopen.sh', ...args);
      assert.equal(result.status, 1, result.stderr);
      assert.equal(result.calls, '2 tab list\n');
    }
    env.TABS = '3.1\ttrue\t\t';
    const closed = run('reopen.sh', '3.10');
    assert.equal(closed.status, 1);
    assert.equal(closed.calls, '2 tab list\n');
  });

  test(`${plugin} は再開先のタスクの設定を使い、送る直前にもタブの空きを確かめる`, (t) => {
    const { env, run, remember } = setup(t, plugin);
    remember('3.10');
    env.TABS = '3.1\ttrue\tbusy\t\n3.10\tfalse\t\t';
    for (const args of [['3.10'], []]) {
      const result = run('reopen.sh', ...args);
      assert.equal(result.status, 0, result.stderr);
      assert.ok(result.calls.startsWith(`2 tab list\n3 ${plugin} reopen 3.10\n3 tab list\n`), result.calls);
      assert.match(result.calls, /^3 tab send 3\.10 \x15.*--model task-3 .*resume conversation --enter --if-idle$/m);
    }
    // 送るときになって断られても、条件を外して送り直さない
    env.REFUSE = 'yes';
    const refused = run('reopen.sh', '3.10');
    assert.equal(refused.status, 1);
    assert.equal(refused.calls.match(/tab send/g)?.length, 1);
    assert.equal(refused.stdout, '');
    // 新しく開くときは従来どおり
    env.REFUSE = 'no';
    const opened = run('open.sh');
    assert.equal(opened.status, 0, opened.stderr);
    assert.match(opened.calls, /^2 tab send 2\.8 \x15.* --enter$/m);
  });
}
