// 自分で打って起動した claude のタブに、アカウントの名前を出す（plugins/claude/terminal/remember.sh と remember.sh）。mise run check:plugins
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { test } from 'node:test';

test('タブの前面にいる claude にだけ、アカウントの名前を出す', (t) => {
  const root = mkdtempSync(join(tmpdir(), 'remember-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const [cli, called] = ['cli', 'called'].map((name) => join(root, name));
  mkdirSync(join(root, '.work'));
  // アプリの代わり。覚えるスクリプトに設定を渡し、タブで前面にいるもの（$FRONT）を答える
  writeFileSync(cli, `#!/bin/sh\ncase "$1 $2" in\n"claude remember") shift 2; exec '${resolve('plugins/claude/remember.sh')}' "$@" ;;\n"tab list") printf '1.2\\ttrue\\t%s\\t\\n' "$FRONT" ;;\n"tab label") echo "$3 $5" > '${called}' ;;\nesac\n`);
  chmodSync(cli, 0o755);
  const label = (front, more) => {
    rmSync(called, { force: true });
    const env = { HOME: root, PATH: '/usr/bin:/bin', TASK_CLI: cli, TASK_TAB: '1.2', TASK_LANGUAGE: 'ja', TASK_PLUGIN_DATA: join(root, 'data'), PLUGIN_ACCOUNTS: '仕事=~/.work', PLUGIN_CONFIG_DIR: '', PLUGIN_COMMAND: '', PLUGIN_USAGE: 'false', CLAUDE_CODE_ENTRYPOINT: 'cli', CLAUDE_CONFIG_DIR: join(root, '.work'), FRONT: front, ...more };
    const { status, stdout } = spawnSync('plugins/claude/terminal/remember.sh', { env, input: '{"session_id":"s1","cwd":"/w"}', encoding: 'utf8' });
    assert.deepEqual([status, stdout], [0, ''], '出力は、会話に入る');
    return existsSync(called) ? readFileSync(called, 'utf8').trim() : null;
  };
  // アプリも、自分の名前を TERM_PROGRAM で渡す
  assert.equal(label('claude', { TERM_PROGRAM: 'App' }), '1.2 仕事');
  assert.equal(label('nvim', { TERM_PROGRAM: 'App' }), null, 'エディターの中のターミナル');
  assert.equal(label('', { TERM_PROGRAM: 'vscode' }), null, 'タブから開いた、別のアプリのターミナル');
  assert.equal(label('tmux', { TMUX: 'x' }), null);
});
