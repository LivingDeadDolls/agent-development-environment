// 使用量のプラグイン（plugins/usage）の、トークンの数え方を、偽の会話の記録で試す
import assert from 'node:assert/strict';
import { execFile, execFileSync } from 'node:child_process';
import { appendFileSync, chmodSync, existsSync, mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const folder = fileURLToPath(new URL('../../plugins/usage', import.meta.url));

test('集計の記録は、まっさらな所で同時に開いても、どれも失敗しない', async () => {
  for (let round = 0; round < 6; round++) {
    const work = mkdtempSync(join(tmpdir(), 'tokens-'));
    const open = () =>
      new Promise((done) =>
        execFile('perl', ['-e', 'sub slurp { local (@ARGV, $/) = @_; scalar <> } require "./count.pl"; database(); 1'], { cwd: folder, env: { PATH: '/usr/bin:/bin', TASK_PLUGIN_DATA: work, TASK_LANGUAGE: 'ja' } }, (_, __, error) => done(error)),
      );
    assert.deepEqual(await Promise.all(Array.from({ length: 12 }, open)), Array(12).fill(''));
    rmSync(work, { recursive: true });
  }
});

test('トークンは、同じ返事を 1 回だけ数え、増えた分だけを読み、値段の分からないものは費用に入れない', async () => {
  const work = mkdtempSync(join(tmpdir(), 'tokens-'));
  const put = (name, text) => {
    mkdirSync(dirname(join(work, name)), { recursive: true });
    writeFileSync(join(work, name), text);
    return join(work, name);
  };
  const settings = [
    { id: 'claude', settings: [{ key: 'config_dir', value: `${work}/other/`, own: null }, { key: 'accounts', value: `仕事=${work}/other`, own: null }] },
    { id: 'codex', settings: [{ key: 'config_dir', value: '', own: null }] },
  ];
  const cli = put('cli', `#!/bin/sh
case "$*" in
  "run plugin.list "*) /bin/cat ${put('settings.json', JSON.stringify(settings))} ;;
  "task list") printf '5\\t1\\ta\\t\\n' ;;
  "config set plugins.usage.tokens true") echo "$*" > ${work}/set ;;
  *) echo "知らない: $*" >&2; exit 1 ;;
esac
`);
  chmodSync(cli, 0o755);
  mkdirSync(join(work, 'data'));
  const environment = { HOME: work, SHELL: '/bin/zsh', PATH: '/usr/bin:/bin:/usr/sbin:/sbin', TASK_CLI: cli, TASK_PLUGIN_DATA: join(work, 'data'), TASK_LANGUAGE: 'ja', PLUGIN_CLAUDE: 'true', PLUGIN_CODEX: 'true', PLUGIN_TOKENS: 'true' };
  const report = (span = '7d', env = {}) => {
    const text = execFileSync(join(folder, 'tokens.pl'), span ? [span] : [], { env: { ...environment, ...env }, encoding: 'utf8', cwd: '/', stdio: ['ignore', 'pipe', 'pipe'] });
    return text && JSON.parse(text);
  };
  const hour = 3_600_000;
  const now = Date.now();
  const at = (back) => new Date(now - back * hour).toISOString();
  const lines = (...all) => all.map((one) => `${JSON.stringify(one)}\n`).join('');
  /** claude の返事の 1 行。本文に、数え間違えそうな文字を入れておく */
  const reply = (id, back, model, usage, more = {}) => ({
    parentUuid: null,
    isSidechain: false,
    cwd: join(work, 'web app'),
    sessionId: 's',
    message: { model, id, type: 'message', role: 'assistant', content: [{ type: 'text', text: 'これは "usage":{"input_tokens":999999} ではない\n' }, { type: 'tool_use', input: { usage: { input_tokens: 5 } } }], usage: { input_tokens: 0, cache_creation_input_tokens: 0, cache_read_input_tokens: 0, output_tokens: 0, ...usage } },
    requestId: `req_${id}`,
    type: 'assistant',
    uuid: `u-${id}`,
    timestamp: at(back),
    ...more,
  });
  const M = 1_000_000;

  // まだ読んでよいと言われていなければ、何も読まない
  assert.deepEqual(report('7d', { PLUGIN_TOKENS: 'false' }), { allowed: false });
  assert.equal(existsSync(join(work, 'data/tokens.db')), false);
  assert.equal(report('allow', { PLUGIN_TOKENS: 'false' }), '');
  assert.ok(existsSync(join(work, 'set')));

  // 1 つの返事が、何行にも分かれる。後の行ほど、出力が増える
  const long = { input_tokens: 0, cache_creation_input_tokens: 3 * M, cache_creation: { ephemeral_1h_input_tokens: M, ephemeral_5m_input_tokens: 2 * M }, cache_read_input_tokens: 10 * M, output_tokens: 0 };
  const first = lines(
    { type: 'summary', summary: '題' },
    { type: 'user', cwd: join(work, 'web app'), message: { role: 'user', content: '"role":"assistant"' }, toolUseResult: { usage: { input_tokens: 7 * M } }, timestamp: at(1) },
    reply('msg_1', 1, 'claude-opus-5-6', { input_tokens: M, output_tokens: 1 }),
    reply('msg_1', 1, 'claude-opus-5-6', { input_tokens: M, output_tokens: M }),
    reply('msg_2', 1, 'claude-opus-5-6[1m]', long),
    reply('msg_3', 30, 'claude-opus-4-5-20251101', { output_tokens: M, speed: 'fast' }),
    reply('msg_4', 1, 'claude-haiku-5-5', { input_tokens: 90_000, cache_read_input_tokens: 10_001 }),
    reply('msg_5', 1, 'claude-haiku-5-5', { input_tokens: 90_000 }),
    reply('msg_6', 1, 'someone-else', { input_tokens: 123 }),
    reply('msg_7', 1, '<synthetic>', {}),
    { type: 'assistant', message: { role: 'assistant', content: [] }, timestamp: '壊れた時刻' },
  );
  const one = put('.claude/projects/-web-app/one.jsonl', `${first}ここは JSON ではない\n`);
  // 分岐した会話には、元の会話が写される（会話の番号だけが変わる）
  utimesSync(one, new Date(now - 2 * hour), new Date(now - 2 * hour));
  put('.claude/projects/-web-app/fork.jsonl', first.replaceAll('"sessionId":"s"', '"sessionId":"f"') + lines(reply('msg_8', 0, 'claude-sonnet-5-6', { output_tokens: M }, { sessionId: 'f' })));
  // git の worktree で動かしたものは、元のリポジトリのもの。消えた worktree は、置き場所の名前から
  put('repo.worktrees/a/.git', `gitdir: ${work}/real/repo/.git/worktrees/a\n`);
  put('other/projects/x/main.jsonl', lines(reply('msg_20', 2, 'claude-sonnet-5-6', { output_tokens: 10 }, { sessionId: 'main', cwd: '/どこか' })));
  put('other/projects/x/main/subagents/agent-1.jsonl', lines(reply('msg_9', 1, 'claude-opus-5-6', { input_tokens: M }, { sessionId: 'main', cwd: join(work, 'repo.worktrees/a/src') }), reply('msg_10', 1, 'claude-opus-5-6', { input_tokens: M }, { sessionId: 'main', cwd: '/どこか' })));
  put('other/projects/x/gone.jsonl', lines(reply('msg_11', 1, 'claude-opus-5-6', { input_tokens: M }, { sessionId: 'gone', cwd: `${work}/日本"語.worktrees/fix/a` })));
  // 古い記録は、読まない
  const old = put('.claude/projects/-web-app/old.jsonl', lines(reply('msg_12', 1, 'claude-opus-5-6', { input_tokens: M })));
  utimesSync(old, new Date(now - 93 * 24 * hour), new Date(now - 93 * 24 * hour));

  // codex は、合計が増えて何度も書かれる。使った分は last にもある
  const total = (input, cached, output) => ({ input_tokens: input, cached_input_tokens: cached, output_tokens: output, reasoning_output_tokens: 1, total_tokens: input + output });
  const count = (back, all, last) => ({ timestamp: at(back), type: 'event_msg', payload: { type: 'token_count', info: all && { total_token_usage: total(...all), ...(last && { last_token_usage: total(...last) }), model_context_window: 400_000 }, rate_limits: null } });
  const turn = (id, model) => ({ timestamp: at(1), type: 'turn_context', payload: { turn_id: id, cwd: '/', model } });
  const talk = lines(
    { timestamp: at(1), type: 'session_meta', payload: { id: 'c1', cwd: join(work, 'web app'), instructions: 'あ"type":"token_count"' } },
    count(1, null),
    turn('t1', 'gpt-6.2-sol'),
    count(1, [200_000, 100_000, 10_000], [200_000, 100_000, 10_000]),
    count(1, [200_000, 100_000, 10_000], [200_000, 100_000, 10_000]),
    turn('t2', 'gpt-6.2-sol'),
    count(1, [500_000, 300_000, 20_000], [300_000, 200_000, 10_000]),
    turn('t3', 'gpt-9'),
    count(1, [500_100, 300_000, 20_000]),
  );
  put('.codex/sessions/2026/12/25/rollout-1.jsonl', talk);
  // 分岐したほうの写しには、分岐した時の時刻が付く。先に読まれても、元の時刻で数える
  mkdirSync(join(work, 'disk'), { recursive: true });
  symlinkSync(join(work, 'disk'), join(work, '.codex/archived_sessions'));
  put('disk/rollout-2.jsonl', talk.replaceAll('"c1"', '"c2"').replaceAll(at(1), at(0)));
  utimesSync(join(work, '.codex/sessions/2026/12/25/rollout-1.jsonl'), new Date(now - 2 * hour), new Date(now - 2 * hour));

  let found = report();
  assert.equal(found.counting, null);
  assert.equal(found.buckets.length, 7);
  const near = (value, expected, what) => assert.ok(Math.abs(value - expected) < 1e-6, `${what}: ${value} が ${expected} でない`);
  /** モデルごとの [入力, 出力, 読み, 書き, 費用, 返事] */
  const by = (all, index) => {
    const sums = {};
    for (const cell of all.cells) {
      const sum = (sums[cell[index]] ??= [0, 0, 0, 0, 0, 0]);
      cell.slice(5).forEach((value, i) => (sum[i] += value));
    }
    return sums;
  };
  let models = by(found, 3);
  assert.deepEqual(models['claude-opus-5-6'].slice(0, 4), [4 * M, M, 10 * M, 3 * M]);
  // 入力 1M×4（$4）、出力 1M（$20）、読み 10M（$0.2）、書き 2M（$5）と 1M（$8）
  near(models['claude-opus-5-6'][4], 16 + 20 + 2 + 10 + 8, 'opus 5.6');
  assert.equal(models['claude-opus-5-6'][5], 5, '返事の数');
  near(models['claude-opus-4-5'][4], 50, '速いモードは 2 倍');
  near(models['claude-haiku-5-5'][4], (90_000 * 0.5 + 10_001 * 0.05 + 90_000 * 0.1) / M, 'haiku は、10 万を超えた返事だけ高い');
  near(models['claude-sonnet-5-6'][4], 10.0001, '分岐した先で増えた分');
  // 入力は、キャッシュを除いた数。2 つ目は 27 万 2 千を超える
  near(models['gpt-6.2-sol'][4], (100_000 * 2 + 100_000 * 0.1 + 10_000 * 10 + 100_000 * 4 + 200_000 * 0.2 + 10_000 * 15) / M, 'codex');
  assert.deepEqual(models['gpt-6.2-sol'].slice(0, 4), [200_000, 20_000, 300_000, 0]);
  assert.deepEqual(found.unpriced, { 'someone-else': 123, 'gpt-9': 100 });
  const projects = by(found, 4);
  assert.deepEqual(Object.keys(projects).sort(), ['/どこか', join(work, 'real/repo'), join(work, 'web app'), `${work}/日本"語`].sort());
  assert.deepEqual(Object.keys(by(found, 2)).sort(), ['', '仕事']);
  // 会話は、one（写しの元）・fork・main（サブエージェントの分も）・gone・codex の 1 つ
  assert.equal(found.talkCount, 5, '写しただけの会話は、数えない');
  near(found.talks.find((talk) => talk[3] === '/どこか')[4], 2 * M, 'サブエージェントの分も、同じ会話');
  assert.deepEqual(found.talks.filter((talk) => talk[3] === join(work, 'web app') && talk[1] === 'claude').map((talk) => talk[9]), [6, 1], '写された分は、元の会話のもの');
  assert.deepEqual([...found.talks].map((talk) => talk[8]).sort((a, b) => b - a), found.talks.map((talk) => talk[8]), '費用の大きい順');

  // 変わっていなければ、読み直しても同じ。数も増えない
  const same = report();
  assert.deepEqual(same, found);
  // 増えた分だけを読む。書いている途中の行は、書き終わってから
  const last = JSON.stringify(reply('msg_13', 0, 'claude-opus-5-6', { input_tokens: M }));
  appendFileSync(one, last.slice(0, 200));
  assert.deepEqual(report().cells, found.cells);
  appendFileSync(one, `${last.slice(200)}\n`);
  near(by(report(), 3)['claude-opus-5-6'][0], 5 * M, '足した分');
  // 日本語のフォルダの記録が増えても、読める
  appendFileSync(join(work, 'other/projects/x/gone.jsonl'), lines(reply('msg_21', 1, 'claude-opus-4-8', { input_tokens: M }, { sessionId: 'gone', cwd: `${work}/日本"語.worktrees/fix/a` })));
  appendFileSync(join(work, 'other/projects/x/gone.jsonl'), lines(reply('msg_22', 1, 'claude-opus-4-8', { input_tokens: M }, { sessionId: 'gone', cwd: '/' })));
  near(by(report(), 3)['claude-opus-4-8'][0], 2 * M, '日本語のフォルダに足した分');
  // 書き直されて短くなっても、数え直さない
  writeFileSync(one, lines(reply('msg_1', 1, 'claude-opus-5-6', { input_tokens: M, output_tokens: M })));
  near(by(report(), 3)['claude-opus-5-6'][0], 5 * M, '短くなった');
  // 記録が消えても、数えたものは残る
  rmSync(one);
  near(by(report(), 3)['claude-opus-5-6'][0], 5 * M, '消えた');

  // 今日の分は、サイドバーの行にも出る。まだ数えてよいと言われていなければ、出さない
  const rows = (env = {}) => execFileSync(join(folder, 'rows.pl'), [], { env: { ...environment, PLUGIN_CLAUDE: 'true', PATH: '/nowhere', SHELL: '/usr/bin/false', ...env }, encoding: 'utf8', cwd: '/' }).split('\n').filter((line) => line.startsWith('今日') || line.startsWith('Today'));
  assert.deepEqual(rows({ PLUGIN_TOKENS: 'false' }), []);
  const [cell] = [report('24h')].map(({ cells }) => cells);
  assert.match(rows()[0], /^今日の費用\t\$\d+\.\d\d ・ \d+(\.\d)?万\t\tAPI/);
  assert.match(rows({ TASK_LANGUAGE: 'en' })[0], /^Today’s cost\t\$\d+\.\d\d ・ \d+(\.\d)?M\t/);
  assert.ok(cell.length);

  // 文脈の量は、開いているタスクのフォルダで一番後に動いた会話のもの
  const place = join(work, '作業 場所');
  mkdirSync(place);
  const context = (env = {}, cwd = place) =>
    execFileSync(join(folder, 'rows.pl'), [], { env: { ...environment, PLUGIN_TOKENS: 'false', PLUGIN_CONTEXT: 'true', TASK_ID: '5', PATH: '/nowhere', SHELL: '/usr/bin/false', ...env }, encoding: 'utf8', cwd })
      .split('\n')
      .filter((line) => line.startsWith('文脈'))
      .map((line) => line.split('\t'));
  assert.deepEqual(context(), []);
  const real = realpathSync(place);
  const slug = real.replace(/[^A-Za-z0-9]/g, '-');
  const spoken = put(`other/projects/${slug}/s.jsonl`, lines(
    reply('c1', 0, 'claude-opus-5-6', { input_tokens: 9 }),
    reply('c2', 0, 'claude-opus-5-6', { input_tokens: 2, cache_read_input_tokens: 90_000, cache_creation_input_tokens: 1_000, output_tokens: 998 }),
    reply('c3', 0, 'claude-opus-5-6', { input_tokens: 5 }, { isSidechain: true }),
    { type: 'user', message: { role: 'user', content: 'x'.repeat(500_000) } },
  ));
  assert.deepEqual(context().map((row) => row.slice(0, 3)), [['文脈（Claude）', '9.2万', '']]);
  utimesSync(spoken, new Date(now - hour), new Date(now - hour));
  put('.codex/sessions/2026/12/24/other.jsonl', lines({ timestamp: at(0), type: 'session_meta', payload: { id: 'x', cwd: '/' } }, count(0, [1, 0, 0], [1, 0, 0])));
  put('.codex/sessions/2026/12/24/here.jsonl', lines({ timestamp: at(0), type: 'session_meta', payload: { id: 'y', cwd: real } }, count(0, [500_000, 0, 20_000], [300_000, 200_000, 20_000]), count(0, null)));
  assert.deepEqual(context().map((row) => [...row.slice(0, 3), row[4]]), [['文脈（Codex）', '80% ・ 32万', '80', 'warning']]);
  assert.deepEqual(context({ PLUGIN_CODEX: 'false' }).map(([title]) => title), ['文脈（Claude）']);
  assert.deepEqual([context({ PLUGIN_CONTEXT: 'false' }), context({}, '/usr')], [[], []]);
  rmSync(join(work, '.codex/sessions/2026/12/24'), { recursive: true });
  rmSync(join(work, 'other/projects', slug), { recursive: true });

  // 24 時間は 1 時間ごと。30 時間前のものは入らない。途中で時が変わってもずれないように、試験を始めた時刻で数える
  put('Stopped.pm', `package Stopped; BEGIN { *CORE::GLOBAL::time = sub () { ${Math.floor(now / 1000)} } } 1;\n`);
  found = report('24h', { PERL5LIB: work, PERL5OPT: '-MStopped' });
  assert.equal(found.buckets.length, 24);
  assert.equal(by(found, 3)['claude-opus-4-5'], undefined);
  assert.deepEqual([...new Set(found.cells.map(([place]) => place))].sort((a, b) => a - b), [21, 22, 23]);
  assert.deepEqual([...new Set(found.cells.filter(([, service]) => service === 'codex').map(([place]) => place))], [22]);
  assert.deepEqual([report('30d').buckets.length, report('90d').buckets.length], [30, 90]);
  // オフにしたものは、出さない
  assert.deepEqual([...new Set(report('7d', { PLUGIN_CODEX: 'false' }).cells.map(([, service]) => service))], ['claude']);
  assert.throws(() => report('5d'));

  // 量が多ければ、裏で数え、終わるまで進み具合を返す
  const filler = `${JSON.stringify({ type: 'user', message: { content: 'x'.repeat(100_000) } })}\n`.repeat(100);
  for (let i = 0; i < 4; i++) put(`.claude/projects/-big/${i}.jsonl`, filler + lines(reply(`msg_big_${i}`, 0, 'claude-opus-5-6', { input_tokens: M })));
  let states = 0;
  for (;;) {
    found = report('7d', { USAGE_MUCH: '1000000' });
    if (!found.counting) break;
    states++;
    assert.ok(found.counting.total > 40_000_000 && found.counting.done <= found.counting.total, JSON.stringify(found.counting));
    await new Promise((done) => setTimeout(done, 200));
  }
  assert.ok(states > 0, '裏で数えなかった');
  near(by(found, 3)['claude-opus-5-6'][0], 9 * M, '裏で数えた分');
  assert.equal(existsSync(join(work, 'data/tokens.progress')), false);
  rmSync(work, { recursive: true, force: true });
});
