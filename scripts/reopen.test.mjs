// 本物の会話や CLI を使わず、保存したタブと tab list の照合を試す。
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

function reopen(t, plugin, saved, list, { listExit = 0, reopenExit = 0 } = {}) {
  const home = mkdtempSync(join(tmpdir(), 'reopen-'));
  t.after(() => rmSync(home, { recursive: true, force: true }));
  const tabs = join(home, 'tabs');
  mkdirSync(tabs);
  for (const tab of saved) writeFileSync(join(tabs, tab), `session-${tab}\n/fixture\n\n`);
  const cli = join(home, 'cli');
  writeFileSync(cli, `#!/bin/sh
echo "$TASK_ID $*" >> "$HOME/calls"
case "$1 $2" in
  "tab list") printf '%s' "$LIST"; exit ${listExit} ;;
  "${plugin} reopen") exit ${reopenExit} ;;
  *) exit 99 ;;
esac
`, { mode: 0o755 });
  // 経過時間ではなく、一覧を読む awk の起動回数を見る。
  writeFileSync(join(home, 'awk'), '#!/bin/sh\necho scan >> "$HOME/scans"\nexec /usr/bin/awk "$@"\n', { mode: 0o755 });
  writeFileSync(join(home, 'scans'), '');
  const env = {
    HOME: home, PATH: `${home}:/usr/bin:/bin`, TASK_PLUGIN_DATA: home, TASK_CLI: cli, TASK_LANGUAGE: 'en',
    LIST: list.map(([tab, command = '']) => `${tab}\tfalse\t${command}\t\n`).join(''),
  };
  const result = spawnSync(join('plugins', plugin, 'reopen.sh'), { env, encoding: 'utf8' });
  if (result.error) throw result.error;
  const lines = (name) => readFileSync(join(home, name), 'utf8').trim().split('\n').filter(Boolean);
  return { status: result.status, calls: lines('calls'), scans: lines('scans').length, saved: readdirSync(tabs).sort() };
}

for (const plugin of ['codex', 'claude']) {
  test(`${plugin} は一覧を一度読み、閉じたタブを忘れ、中断した会話だけを保存ファイルの順で再開する`, (t) => {
    const saved = ['3.1', '3.10', '3.2', '3.3', '4.1'];
    const list = [['4.1'], ['3.2'], ['3.10'], ['3.1', 'running'], ['9.1']];
    const result = reopen(t, plugin, saved, list);
    assert.equal(result.status, 0);
    assert.deepEqual(result.calls, ['tab list', `3 ${plugin} reopen 3.10`, `3 ${plugin} reopen 3.2`, `4 ${plugin} reopen 4.1`]);
    assert.deepEqual(result.saved, ['3.1', '3.10', '3.2', '4.1']);
    assert.ok(result.scans <= 1);
  });

  test(`${plugin} は一覧の途中で失敗したら、再開も削除もしない`, (t) => {
    const saved = ['3.1', '3.10', '4.1'];
    const result = reopen(t, plugin, saved, [['3.1']], { listExit: 64 });
    assert.deepEqual(result, { status: 64, calls: ['tab list'], scans: 0, saved });
  });

  test(`${plugin} は再開に失敗したら、それより後の記録に触れない`, (t) => {
    const result = reopen(t, plugin, ['3.1', '3.10', '3.2', '4.1'], [['4.1'], ['3.10']], { reopenExit: 65 });
    assert.equal(result.status, 65);
    assert.deepEqual(result.calls, ['tab list', `3 ${plugin} reopen 3.10`]);
    assert.deepEqual(result.saved, ['3.10', '3.2', '4.1']);
  });
}
