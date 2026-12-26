// 最初の指示で、タブの短い名前を付ける（plugins/claude と codex の title.sh）。偽物の claude と codex で試す。mise run check:plugins
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { test } from 'node:test';
import { setTimeout } from 'node:timers/promises';

function setup(t, program, answer) {
  const root = mkdtempSync(join(tmpdir(), 'title-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const at = (name) => join(root, name);
  const put = (name, text) => (writeFileSync(at(name), text), chmodSync(at(name), 0o755), at(name));
  const read = (name) => (existsSync(at(name)) ? readFileSync(at(name), 'utf8') : '');
  mkdirSync(at('web'));
  // エージェントの代わり。聞かれたことを残し、決まった返事をする
  const agent = put(program, `#!/bin/sh\nfor one in "$@"; do last=$one; done\nif [ "$last" = - ]; then cat; else echo "$last"; fi >> '${at('asked')}'\necho '${answer}'\n`);
  // アプリの代わり。タブの一覧は、ファイルに書いたもの
  const cli = put('cli', `#!/bin/sh\ncase "$1 $2" in\n"claude title") exec '${resolve('plugins/claude/title.sh')}' "$3" "$4" ;;\n"tab name") echo "$3 $4" >> '${at('named')}' ;;\n"tab list") if [ "$3" = --json ]; then cat '${at('tabs.json')}'; else printf '1.2\\ttrue\\t${program}\\t\\n'; fi ;;\nesac\n`);
  const env = { HOME: root, PATH: '/usr/bin:/bin:/usr/sbin:/sbin', SHELL: '/bin/sh', TASK_CLI: cli, TASK_TAB: '1.2', TASK_LANGUAGE: 'ja', TASK_PLUGIN_DATA: at('data'), PLUGIN_COMMAND: agent, PLUGIN_ACCOUNTS: '', PLUGIN_CONFIG_DIR: '', PLUGIN_USAGE: 'false', PLUGIN_GENERATE_NAMES: 'true', PLUGIN_NAMES_MODEL: '', PLUGIN_NAMES_EFFORT: '' };
  const run = (script, { input = '', cwd, ...more } = {}) => {
    const { status, stdout, stderr } = spawnSync(resolve(script), { cwd, input, encoding: 'utf8', env: { ...env, ...more } });
    assert.deepEqual([status, stdout], [0, ''], stderr);
  };
  return { at, put, read, run };
}

test('claude: 会話の最初の指示で 1 回だけ付ける。オフなら付けない', async (t) => {
  const { read, run } = setup(t, 'claude', '{"structured_output":{"name":"PRの内容確認"}}');
  const say = (session_id, prompt, more) => run('plugins/claude/terminal/title.sh', { input: JSON.stringify({ session_id, prompt }), CLAUDE_CODE_ENTRYPOINT: 'cli', ...more });
  const until = async (name, text) => {
    for (let i = 0; i < 100 && read(name) !== text; i++) await setTimeout(50);
    assert.equal(read(name), text);
  };
  say('off', 'a', { PLUGIN_GENERATE_NAMES: 'false' });
  say('print', 'a', { CLAUDE_CODE_ENTRYPOINT: 'sdk-cli' });
  say('s-1', 'PR #10555 の内容を\n確認する "$HOME"');
  await until('named', '1.2 PRの内容確認\n');
  assert.equal(read('asked'), 'PR #10555 の内容を\n確認する "$HOME"\n');
  assert.equal(read('data/names/s-1'), 'PRの内容確認\n', '再開したときに、付け直せるように');
  say('s-1', '次の指示');
  say('../x', 'b');
  await setTimeout(600);
  assert.deepEqual([read('named'), read('asked').includes('次の指示')], ['1.2 PRの内容確認\n', false]);
});

test('codex: 題になった最初の指示で付ける。もう名前があるか、題がフォルダの名前だけなら、付けない', (t) => {
  const { at, put, read, run } = setup(t, 'codex', '{"name":"PRの内容確認"}');
  const start = (tab, more) => {
    put('tabs.json', JSON.stringify([{ tab: '1.20', title: 'ほか' }, { tab: '1.2', ...tab }]));
    run('plugins/codex/title.sh', { cwd: at('web'), ...more });
  };
  start({ title: 'web', name: null });
  start({ title: 'a | web', name: 'もうある' });
  start({ title: 'a | web', name: null }, { PLUGIN_GENERATE_NAMES: 'false' });
  assert.deepEqual([read('named'), read('asked')], ['', '']);
  start({ title: 'PR #10555の内容を確認する | web', name: null });
  assert.match(read('asked'), /First instruction:\nPR #10555の内容を確認する\n$/);
  assert.equal(read('named'), '1.2 PRの内容確認\n');
});
