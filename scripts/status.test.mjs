// 見出しに出す情報を、claude のステータスラインとして受け取る（plugins/claude/open.sh・status.pl・terminal/status.pl）。本物の設定には触らない。mise run check:plugins
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { setTimeout } from 'node:timers/promises';

function setup(t) {
  const root = mkdtempSync(join(tmpdir(), 'status-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const put = (name, text) => {
    const path = join(root, name);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, text);
    return path;
  };
  mkdirSync(join(root, 'data'));
  mkdirSync(join(root, '仕事'));
  // 渡されたものを 1 行ずつ残す。quote は、アプリの CLI と同じく、シェルに渡せる形にする
  const cli = put('cli', `#!/bin/sh\n[ "$1" != quote ] || { shift; printf "'%s'" "$1"; exit; }\n[ "$1 $2" != "tab open" ] || echo 1.2\nprintf '%s\\n' "$@" > "${root}/$1-$2.new"; mv "${root}/$1-$2.new" "${root}/$1-$2"\n`);
  chmodSync(cli, 0o755);
  const env = { HOME: join(root, 'home'), PATH: '/usr/bin:/bin', TASK_CLI: cli, TASK_TAB: '1.2', TASK_LANGUAGE: 'ja', TASK_PLUGIN_DATA: join(root, 'data'), PLUGIN_SESSION_INFO: 'true' };
  const run = (script, args = [], { input = '', ...more } = {}) => execFileSync(`plugins/claude/${script}`, args, { encoding: 'utf8', input, env: { ...env, ...more } });
  const sent = async (name) => {
    for (let i = 0; i < 100 && !existsSync(join(root, name)); i++) await setTimeout(50);
    return readFileSync(join(root, name), 'utf8').trimEnd().split('\n');
  };
  return { root, put, run, sent };
}

test('利用者のステータスラインには、同じ JSON を渡して、出力をそのまま出す。アプリにも渡す', async (t) => {
  const { root, put, run, sent } = setup(t);
  const line = (command) => JSON.stringify({ statusLine: { type: 'command', command, padding: 2 } });
  const input = JSON.stringify({ workspace: { project_dir: join(root, '仕事') }, version: '1' });
  assert.equal(run('terminal/status.pl', [], { input }), '', '利用者のものが無ければ、何も出さない');
  assert.deepEqual(await sent('claude-status'), ['claude', 'status', input]);
  rmSync(join(root, 'claude-status'));
  put('home/.claude/settings.json', line('printf "usual "; cat'));
  assert.equal(run('terminal/status.pl', [], { input, TMUX: '1' }), `usual ${input}`);
  put('仕事/.claude/settings.local.json', `# コメント\n${line('echo ここの $COLUMNS')}`);
  assert.equal(run('terminal/status.pl', [], { input, TMUX: '1', COLUMNS: '80' }), 'ここの 80\n', 'プロジェクトのものを優先する');
  put('account/settings.json', line('exit 3'));
  assert.throws(() => run('terminal/status.pl', [], { input: '{}', TMUX: '1', CLAUDE_CONFIG_DIR: join(root, 'account') }), { status: 3 });
  assert.ok(!existsSync(join(root, 'claude-status')), 'tmux の中のことは、タブに付けない');
});

test('起動の引数で受け取り、利用者の余白を引き継ぐ。オフか、--settings を自分で書いていれば、付けない', async (t) => {
  const { root, put, run, sent } = setup(t);
  put('home/.claude/settings.json', '{"statusLine":{"type":"command","command":"x","padding":2}}');
  const start = async (more) => {
    rmSync(join(root, 'tab-send'), { force: true });
    run('open.sh', [], { FOLDER: join(root, '仕事'), PLUGIN_ACCOUNT_SETTINGS: 'shared', PLUGIN_COMMAND: '', PLUGIN_ARGS: '', PLUGIN_MODEL: 'opus', PLUGIN_PERMISSION_MODE: '', PLUGIN_EFFORT: '', PLUGIN_ACCOUNTS: '', PLUGIN_CONFIG_DIR: '', ...more });
    return (await sent('tab-send')).join('\n');
  };
  const file = (await start()).match(/claude --settings='([^']*)' --model 'opus'/)?.[1];
  const { statusLine } = JSON.parse(readFileSync(file, 'utf8'));
  assert.deepEqual([statusLine.padding, statusLine.type], [2, 'command']);
  assert.equal(execFileSync('/bin/sh', ['-c', statusLine.command], { encoding: 'utf8', input: '{}', env: { HOME: root } }), '', '渡したコマンドが、そのまま動く');
  await start();
  assert.equal(readdirSync(join(root, 'data')).length, 1, '同じ中身なら、増やさない');
  for (const more of [{ PLUGIN_SESSION_INFO: 'false' }, { PLUGIN_ARGS: '--settings x.json' }]) assert.doesNotMatch(await start(more), /--settings=/);
});

test('見出しに出す形にする。分からないものは出さず、名前が無ければ、最初の指示の先頭の一文にする', async (t) => {
  const { root, put, run, sent } = setup(t);
  const heading = async (now, more) => {
    rmSync(join(root, 'tab-info'), { force: true });
    run('status.pl', [JSON.stringify(now)], more);
    const [, , tab, info = ''] = await sent('tab-info');
    assert.equal(tab, '1.2');
    return info && JSON.parse(info);
  };
  const said = (content, more) => JSON.stringify({ type: 'user', message: { content }, ...more });
  const transcript_path = put('記録.jsonl', [said('足されたもの', { isMeta: true }), said('<command-name>/x</command-name>'), said([{ type: 'image' }, { type: 'text', text: '\n## v1.2 のログインを直して。急ぎ' }]), said('次')].join('\n'));
  const full = await heading({
    transcript_path,
    session_id: 'abc',
    version: '2.1',
    model: { display_name: 'Opus 5.6' },
    effort: { level: 'medium' },
    cost: { total_duration_ms: 60000 },
    context_window: { total_input_tokens: 1234567, context_window_size: 2000000, used_percentage: 61.7 },
    rate_limits: { five_hour: { used_percentage: 41.6 }, seven_day: { used_percentage: 0 } },
    prompt_cache: { expires_at: 1798295800, hit_ratio: 0.9 },
  });
  assert.equal(full.name, 'v1.2 のログインを直して。');
  assert.deepEqual(
    full.items.map(({ title, text, until }) => [title, text ?? until]),
    [['モデル', 'Opus 5.6 / medium'], ['コンテキスト', '62%'], ['5h', '42%'], ['7d', '0%'], ['キャッシュ', 1798295800]],
  );
  const [tokens, hit, elapsed, ...rest] = full.more;
  assert.deepEqual([tokens.text, hit.text, ...rest.map(({ text }) => text)], ['1,234,567 / 2,000,000', '90%', 'abc', '2.1']);
  assert.ok(Math.abs(Date.now() / 1000 - 60 - elapsed.since) < 30);
  assert.deepEqual(await heading({ context_window: { used_percentage: null }, rate_limits: null, prompt_cache: { expires_at: null } }), { items: [], more: [] });
  assert.equal((await heading({ transcript_path, session_name: 'コスト・レイテンシ削減' })).name, 'コスト・レイテンシ削減');
  assert.equal(await heading({ version: '1' }, { PLUGIN_SESSION_INFO: 'false' }), '', 'オフにしたら、外す');
});
