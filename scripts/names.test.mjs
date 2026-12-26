// 名前を生成するスクリプト（plugins/*/names.sh）を、偽物の claude と codex で試す。mise run check:plugins
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

const names = (worktree, branch) => ({ worktree, branch });

for (const plugin of ['claude', 'codex']) {
  test(`${plugin}: 返事から、ワークツリー名とブランチ名を 1 行ずつ出す。名前でなければ、理由を出して失敗する`, (t) => {
    const home = mkdtempSync(join(tmpdir(), 'names-'));
    t.after(() => rmSync(home, { recursive: true, force: true }));
    const command = join(home, 'mock');
    writeFileSync(command, '#!/bin/sh\nfor one in "$@"; do last=$one; done\necho "$*" > "$HOME/args"\necho "$last" > "$HOME/asked"\n[ "$last" != - ] || cat > "$HOME/asked"\ncat "$HOME/said"\n[ ! -e "$HOME/bad" ] || { echo "no login" >&2; exit 1; }\n', { mode: 0o755 });
    const run = (said, model = '', effort = '', ...rules) => {
      writeFileSync(join(home, 'said'), typeof said === 'string' ? said : JSON.stringify(plugin === 'claude' ? { structured_output: said } : said));
      const env = { HOME: home, PATH: '/usr/bin:/bin:/usr/sbin:/sbin', SHELL: '/bin/sh', TASK_LANGUAGE: 'ja', PLUGIN_COMMAND: command, PLUGIN_ACCOUNTS: '', PLUGIN_CONFIG_DIR: '', PLUGIN_USAGE: 'false', PLUGIN_NAMES_MODEL: model, PLUGIN_NAMES_EFFORT: effort };
      const { status, stdout, stderr } = spawnSync(`plugins/${plugin}/names.sh`, ['検索を "速く" する', ...rules], { env, encoding: 'utf8' });
      return [status, stdout.trim(), stderr.trim()];
    };
    assert.deepEqual(run(names('speed-up', 'feat/speed-up')), [0, 'speed-up\nfeat/speed-up', '']);
    assert.match(readFileSync(join(home, 'asked'), 'utf8'), /検索を "速く" する\n$/);
    const args = () => readFileSync(join(home, 'args'), 'utf8');
    assert.doesNotMatch(args(), /--model|effort/, '決めていなければ、そのエージェントの既定のもの');
    run(names('a', 'b'), 'small', 'low');
    assert.match(args(), plugin === 'claude' ? /--model small --effort low / : /--model small -c model_reasoning_effort=low /);
    for (const odd of [names('a b', 'x'), names('ok', '名前'), {}]) {
      const [status, out, why] = run(odd);
      assert.deepEqual([status, out], [1, ''], JSON.stringify(odd));
      assert.ok(why.includes(JSON.stringify(odd)), why);
    }
    // 命名規則を決めたものだけ、書き方を任せる
    const how = () => (plugin === 'claude' ? args() : readFileSync(join(home, 'asked'), 'utf8'));
    assert.match(how(), /worktree: 2-5 lowercase[^]*branch: the same words/);
    assert.deepEqual(run(names('検索_1', 'ok'), '', '', '日本語 "$HOME" `id`', ''), [0, '検索_1\nok', '']);
    assert.match(how(), /worktree: a folder name[^\n]*: 日本語 "\$HOME" `id`\nbranch: the same words/);
    assert.deepEqual(run(names('ok', 'PROJ-1/A'), '', '', '', 'PROJ-'), [0, 'ok\nPROJ-1/A', '']);
    assert.equal(run(names('ok', 'a b'), '', '', '', 'x')[0], 1);
    writeFileSync(join(home, 'bad'), '');
    assert.deepEqual(run(''), [1, '', 'no login']);
    if (plugin === 'claude') assert.deepEqual(run('{"is_error":true,"result":"Please run /login"}').slice(0, 2), [1, '']);
  });
}
