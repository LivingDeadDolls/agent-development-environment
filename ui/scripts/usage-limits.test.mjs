// 使用量のプラグイン（plugins/usage）を、偽の claude・codex と、偽の CLI で試す
import assert from 'node:assert/strict';
import { execFile, execFileSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const folder = fileURLToPath(new URL('../../plugins/usage', import.meta.url));

test('使用量の行と一覧は、取れたものと取れないものを言い分け、アカウントを替えられ、上限に近づくと 1 回だけ知らせる', async () => {
  const work = mkdtempSync(join(tmpdir(), 'usage-'));
  const put = (name, text) => {
    mkdirSync(dirname(join(work, name)), { recursive: true });
    writeFileSync(join(work, name), text);
    chmodSync(join(work, name), 0o755);
    return join(work, name);
  };
  const minute = 60_000;
  const now = Date.now();
  const clock = (at) => {
    const day = new Date(at);
    const time = `${day.getHours()}:${String(day.getMinutes()).padStart(2, '0')}`;
    return day.toDateString() === new Date().toDateString() ? time : `${day.getMonth() + 1}/${day.getDate()} ${time}`;
  };
  // 5 時間の枠は、半分過ぎている。週の枠は、4 分の 1
  const [soon, later] = [now + 150 * minute, now + 7560 * minute];
  const claude = (response) => JSON.stringify({ type: 'control_response', response: { subtype: 'success', request_id: 'usage', response } });
  const limits = [
    { kind: 'session', group: 'session', percent: 42, severity: 'normal', resets_at: new Date(soon).toISOString(), scope: null, is_active: true },
    { kind: 'weekly_all', group: 'weekly', percent: 81, severity: 'warning', resets_at: new Date(later).toISOString().replace('Z', '+00:00'), scope: null },
    { kind: 'weekly_scoped', group: 'weekly', percent: 7, severity: 'critical', resets_at: null, scope: { model: { display_name: 'Opus' }, surface: null } },
    { kind: 'new_kind', percent: 1.4, resets_at: null },
  ];
  const window = (usedPercent, windowDurationMins, at) => ({ usedPercent, windowDurationMins, resetsAt: at && Math.floor(at / 1000) });
  const codex = (more) => JSON.stringify({ id: 2, ...more });
  // 設定は config（全体）と own（プロジェクト 1 で変えたもの）に持つ。set は、そこに書く
  const cli = put('cli', `#!/bin/sh
echo "$*" >> ${work}/called
case "$*" in
  "config list") cat ${work}/config ;;
  "config list --project 1") cat ${work}/own; grep config_dir ${work}/config | grep -v claude ;;
  "config list --project 2") grep config_dir ${work}/config ;;
  "config set "*" --project "*) printf '%s\\t%s\\n' "$3" "$4" > ${work}/own; echo "$4" ;;
  "config set "*) grep -v "^$3" ${work}/config > ${work}/new; printf '%s\\t%s\\n' "$3" "$4" >> ${work}/new; mv ${work}/new ${work}/config; echo "$4" ;;
  "task list") printf '5\\t1\\ta\\t\\n6\\t2\\tb\\t\\n' ;;
  "tab list --task 6 --json") cat ${work}/tabs.json ;;
  "tab open --task 6 --kind usage.main") echo 6.9 ;;
  "tab focus "* | "notice show "*) ;;
  *) echo "知らない: $*" >&2; exit 1 ;;
esac
`);
  // 聞かれたことと、渡された場所を残す。入力を閉じられるか、返事をするまで終わらない
  put('bin/claude', `#!/bin/sh
echo "claude \${CLAUDE_CONFIG_DIR-} $*" >> ${work}/asked
read -r line
echo '{"type":"system"}'
case $line in *get_usage*skip_behaviors*) cat ${work}/claude.json ;; esac
exec sleep 60
`);
  put('bin/codex', `#!/bin/sh
echo "codex \${CODEX_HOME-} $*" >> ${work}/asked
while read -r line; do case $line in *rateLimits/read*) cat ${work}/codex.json ;; *'"id":1'*) echo '{"id":1,"result":{}}' ;; esac; done
echo '{"id":2,"error":{"code":1,"message":"閉じられた"}}'
`);
  const lines = (name) => (existsSync(join(work, name)) ? readFileSync(join(work, name), 'utf8').trim().split('\n') : []);
  const asked = () => lines('asked');
  const environment = { HOME: work, SHELL: '/bin/zsh', PATH: '/usr/bin:/bin:/usr/sbin:/sbin', TASK_CLI: cli, TASK_PLUGIN_DATA: join(work, 'data'), TASK_LANGUAGE: 'ja', PLUGIN_CLAUDE: 'true', PLUGIN_CODEX: 'true', PLUGIN_REMAINING: 'false' };
  const go = (script, args = [], env = {}) => execFileSync(join(folder, script), args, { env: { ...environment, ...env }, encoding: 'utf8', cwd: '/', stdio: ['ignore', 'pipe', 'pipe'] });
  /** 行と、その行を押したときの項目 */
  const run = (env = {}) => {
    const rows = [];
    const items = [];
    for (const line of go('rows.pl', [], env).split('\n').filter(Boolean)) {
      if (line.startsWith('\t')) items.at(-1).push(line.slice(1).split('\t'));
      else (rows.push(line.split('\t')), items.push([]));
    }
    return { rows, items };
  };
  const fresh = () => {
    for (const name of ['data', 'asked', 'called']) rmSync(join(work, name), { recursive: true, force: true });
    mkdirSync(join(work, 'data'));
  };
  const answers = (one, two) => {
    put('claude.json', `${one}\n`);
    put('codex.json', `${two}\n`);
  };
  const age = (minutes) => {
    for (const name of readdirSync(join(work, 'data'))) utimesSync(join(work, 'data', name), new Date(Date.now() - minutes * minute), new Date(Date.now() - minutes * minute));
  };
  const usual = `plugins.claude.command\t${work}/bin/claude\nplugins.codex.command\t~/bin/codex\nplugins.codex.config_dir\t\n`;
  put('config', `${usual}plugins.claude.config_dir\t\nplugins.claude.accounts\t個人=~/.claude, 仕事 = ~/work account\n`);
  put('own', 'plugins.claude.config_dir\t~/work account\n');
  fresh();

  answers(claude({ rate_limits_available: true, rate_limits: { limits } }), codex({ result: { rateLimits: { primary: window(100, 300, soon), secondary: window(12, 10080, later) } } }));
  let { rows, items } = run();
  // 目印は、過ぎた割合。今の速さで使い切る時刻は、戻るまでに使い切るときだけ
  const tidy = (rows) => rows.map((row) => [...row.slice(0, 5), row[5] && String(Math.round(row[5]))]);
  const out = now + 7560 * minute - 10080 * minute + (2520 * minute * 100) / 81;
  assert.deepEqual(tidy(rows), [
    ['Claude 5 時間', `42% ・ ${clock(soon)} まで`, '42', `5 時間の枠を 42% 使っています。${clock(soon)} に戻ります`, '', '50'],
    ['Claude 週', `81% ・ ${clock(later)} まで`, '81', `週の枠を 81% 使っています。${clock(later)} に戻ります。このペースだと ${clock(out)} に使い切ります`, 'warning', '25'],
    ['Claude 週（Opus）', '7%', '7', '週（Opus）の枠を 7% 使っています', 'error', ''],
    ['Claude new_kind', '1%', '1.4', 'new_kindの枠を 1% 使っています', '', ''],
    ['Codex 5 時間', `100% ・ ${clock(soon)} まで`, '100', `5 時間の枠を 100% 使っています。${clock(soon)} に戻ります`, 'error', '50'],
    ['Codex 週', `12% ・ ${clock(later)} まで`, '12', `週の枠を 12% 使っています。${clock(later)} に戻ります`, '', '25'],
  ]);
  const open = ['詳しく見る', '', 'open'];
  assert.deepEqual(items[0], [['指定なし', 'selected', 'use', 'claude', ''], ['個人', '', 'use', 'claude', '~/.claude'], ['仕事', '', 'use', 'claude', '~/work account'], open]);
  assert.deepEqual([items[1], items[4]], [items[0], [open]]);
  assert.equal(asked().length, 2);

  // 残りの割合。言語を変えると、その言語で出す。どちらも、聞き直さない
  assert.deepEqual(tidy(run({ PLUGIN_REMAINING: 'true' }).rows).slice(0, 2).map(([, value, ratio, , , mark]) => [value, ratio, mark]), [[`残り 58% ・ ${clock(soon)} まで`, '58', '50'], [`残り 19% ・ ${clock(later)} まで`, '19', '75']]);
  assert.deepEqual(run({ TASK_LANGUAGE: 'en' }).rows.slice(1, 3).map((row) => row.slice(0, 4)), [
    ['Claude weekly', `81% ・ until ${clock(later)}`, '81', `81% of the weekly limit used. Resets at ${clock(later)}. At this pace, you’ll run out at ${clock(out)}`],
    ['Claude weekly (Opus)', '7%', '7', '7% of the weekly (Opus) limit used'],
  ]);
  run();
  assert.equal(asked().length, 2);

  // プロジェクトだけのアカウントがあれば、そちらを聞く
  run({ TASK_ID: '6' });
  assert.equal(asked().length, 2);
  ({ rows, items } = run({ TASK_ID: '5' }));
  assert.match(rows[0][3], /^仕事: 5 時間の枠を/);
  assert.deepEqual(items[0].map(([, chosen]) => chosen), ['', '', 'selected', '']);
  assert.deepEqual([asked().length, asked()[2].startsWith(`claude ${work}/work account -p`)], [3, true]);
  age(5);
  run();
  assert.equal(asked().length, 5);

  // 一覧は、登録してある全部。余裕の少ない順。now を付けると、聞き直す
  fresh();
  let all = JSON.parse(go('limits.pl', [], { TASK_ID: '5' }));
  assert.deepEqual(all.map(({ service, account, folder, active, most }) => [service, account, folder, active, most]), [['codex', '', '', true, 100], ['claude', '個人', '~/.claude', false, 81], ['claude', '仕事', '~/work account', true, 81], ['claude', '指定なし', '', false, 81]]);
  assert.deepEqual([all[0].name, all[1].rows.length, all[1].rows[0].title, all[1].rows[0].ratio, asked().length], ['Codex', 4, '5 時間', 42, 4]);
  go('limits.pl', []);
  assert.equal(asked().length, 4, '保存したものを使う');
  go('limits.pl', ['now']);
  assert.equal(asked().length, 8);

  // アカウントを替える。プロジェクトだけの値で動いていれば、それを替える
  const value = (name) => /claude\.config_dir\t(.*)/.exec(readFileSync(join(work, name), 'utf8'))[1];
  go('use.pl', ['claude', '~/.claude'], { TASK_ID: '6' });
  assert.deepEqual([value('config'), value('own')], ['~/.claude', '~/work account']);
  go('use.pl', ['claude', ''], { TASK_ID: '5' });
  assert.deepEqual([value('config'), value('own')], ['~/.claude', '']);
  go('use.pl', ['claude', '~/work account']);
  assert.equal(value('config'), '~/work account');
  // 全体と同じ値を、プロジェクトにも書いてあると、全体を替えただけでは変わらない
  put('own', 'plugins.claude.config_dir\t~/work account\n');
  go('use.pl', ['claude', '~/.claude'], { TASK_ID: '5' });
  assert.deepEqual([value('config'), value('own')], ['~/.claude', '~/.claude']);

  // ページは、開いてあればそれを、無ければ開いて、前に出す
  put('tabs.json', JSON.stringify([{ tab: '6.1', kind: 'terminal' }, { tab: '6.4', kind: 'usage.main' }]));
  go('open.pl', [], { TASK_ID: '6' });
  assert.equal(lines('called').at(-1), 'tab focus 6.4');
  put('tabs.json', '[]');
  go('open.pl', [], { TASK_ID: '6' });
  assert.deepEqual(lines('called').slice(-2), ['tab open --task 6 --kind usage.main', 'tab focus 6.9']);
  assert.throws(() => go('open.pl'), ({ stderr }) => stderr === '先にタスクを開いてください\n');
  assert.throws(() => go('open.pl', [], { TASK_ID: '7' }), ({ stderr }) => /^知らない: tab list/.test(stderr));

  // 上限に近づいたときと達したときに、1 回ずつ知らせる
  put('config', `${usual}plugins.claude.config_dir\t~/.claude\nplugins.claude.accounts\t個人=~/.claude, 仕事 = ~/work account\n`);
  const notices = (env = {}) => {
    rmSync(join(work, 'called'), { force: true });
    go('watch.pl', [], env);
    return lines('called').filter((line) => /^(notice|config set)/.test(line));
  };
  const claudeAt = (percent, severity = 'normal') => claude({ rate_limits_available: true, rate_limits: { limits: [{ kind: 'session', percent, severity, resets_at: new Date(soon).toISOString() }] } });
  const codexAt = (percent) => codex({ result: { rateLimits: { primary: window(percent, 10080, null), secondary: null } } });
  fresh();
  answers(claudeAt(79), codexAt(10));
  assert.deepEqual(notices(), []);
  answers(claudeAt(80), codexAt(100));
  assert.deepEqual(notices(), [], '4 分は、聞き直さない');
  age(5);
  const over = now - 150 * minute + (150 * minute * 100) / 80;
  assert.deepEqual(notices(), [`notice show Claude（5 時間）の上限が近づいています --detail 5 時間の枠を 80% 使っています。${clock(soon)} に戻ります。このペースだと ${clock(over)} に使い切ります`, 'notice show Codex（週）の上限に達しました']);
  age(5);
  assert.deepEqual(notices(), [], '同じ枠のことは、1 回だけ');
  // 達したら、ほかのアカウントのうち余裕のあるものを勧める。どれも同じ答えなら、勧めない
  answers(claudeAt(100), codexAt(100));
  age(2);
  assert.deepEqual(notices(), []);
  assert.deepEqual(notices({ TASK_EVENT: 'tab-error' }), [`notice show Claude（5 時間）の上限に達しました --detail ${clock(soon)} に戻ります`], 'エラーのときは、早めに聞き直す');
  put('bin/claude', `#!/bin/sh
echo "claude \${CLAUDE_CONFIG_DIR-} $*" >> ${work}/asked
read -r line
case \${CLAUDE_CONFIG_DIR-} in *work*) sed 's/"percent":100/"percent":12/' ${work}/claude.json ;; *) cat ${work}/claude.json ;; esac
exec sleep 60
`);
  fresh();
  assert.deepEqual(JSON.parse(go('limits.pl', [])).map(({ account, most }) => [account, most]), [['個人', 100], ['指定なし', 100], ['', 100], ['仕事', 12]]);
  fresh();
  assert.match(notices()[0], /に戻ります。アカウント「仕事」は 12% です。サイドバーの使用量から切り替えられます$/);
  assert.equal(value('config'), '~/.claude');
  fresh();
  assert.deepEqual(notices({ PLUGIN_AUTO_SWITCH: 'true' }).map((line) => line.replace(/ --detail .*。/, ' … ')), ['config set plugins.claude.config_dir ~/work account', 'notice show Claude（5 時間）の上限に達しました … 次に開く会話から、アカウント「仕事」（12%）を使います', 'notice show Codex（週）の上限に達しました']);
  assert.equal(value('config'), '~/work account');
  assert.deepEqual(notices({ PLUGIN_NOTIFY: 'false' }), []);

  // 取れないとき
  put('config', `${usual}plugins.claude.config_dir\t\nplugins.claude.accounts\t\n`);
  const values = () => run().rows.map(([title, value, ratio]) => [title, value, ratio]);
  fresh();
  answers(claude({ rate_limits_available: false, rate_limits: null }), codex({ error: { code: -32600, message: 'codex account authentication required to read rate limits' } }));
  assert.deepEqual(values(), [['Claude', '枠なし', ''], ['Codex', '枠なし', '']]);
  all = JSON.parse(go('limits.pl'));
  assert.deepEqual([all[0].rows, all[0].note], [[], '枠なし。ログインしていないか、API キーで使っているため、プランの枠がありません']);
  answers(claude({ rate_limits_available: true, rate_limits: { limits } }), codex({ result: { rateLimits: { primary: window(5, 300, null), secondary: null } } }));
  fresh();
  const good = run().rows;
  assert.equal(good.length, 5);
  // 前に取れていれば、取れない間は、それを出し続ける。1 分は聞き直さない
  answers(claude({ rate_limits_available: true, rate_limits: null }), codex({ error: { code: 1, message: 'offline' } }));
  age(10);
  assert.deepEqual(tidy(run().rows), tidy(good));
  const times = asked().length;
  assert.deepEqual([tidy(run().rows), asked().length], [tidy(good), times]);
  age(70);
  assert.deepEqual(values().map(([, value]) => value), ['取得できません', '取得できません']);
  fresh();
  assert.deepEqual(values(), [['Claude', '取得できません', ''], ['Codex', '取得できません', '']]);
  fresh();
  answers('{"type":"control_response","response":{}}', codex({ result: {} }));
  assert.deepEqual(values(), [['Claude', '取得できません', ''], ['Codex', '取得できません', '']], '形が変わった');
  fresh();
  answers(claude({ rate_limits_available: true, rate_limits: { five_hour: { utilization: 3, resets_at: null }, seven_day: null } }), codex({ result: { rateLimits: { primary: null, secondary: null } } }));
  assert.deepEqual(values(), [['Claude 5 時間', '3%', '3'], ['Codex', '枠なし', '']]);
  // 実行ファイルを変えると、すぐ聞き直す。ログインシェルに聞くのは、1 日に 1 回
  put('.zshrc', `echo started >> ${work}/shells\nalias claude='claude --x'\necho hello\n`);
  put('config', 'plugins.claude.command\t\nplugins.codex.command\t/no/such/codex\n');
  assert.deepEqual(values(), [['Claude', '見つかりません', ''], ['Codex', '見つかりません', '']]);
  age(10);
  values();
  assert.equal(readFileSync(join(work, 'shells'), 'utf8'), 'started\n');
  fresh();
  put('.zshrc', `alias claude='claude --x'\nPATH=${work}/bin:$PATH\n`);
  answers(claude({ rate_limits_available: true, rate_limits: { limits } }), codex({ result: {} }));
  assert.equal(values().length, 5, '別名があっても見つかる');
  // 続けて呼ばれても、1 組ずつ
  fresh();
  put('config', usual);
  answers(claude({ rate_limits_available: true, rate_limits: { limits } }), codex({ result: { rateLimits: { primary: window(5, 300, null), secondary: null } } }));
  const same = await Promise.all([1, 2, 3].map(() => new Promise((done, fail) => execFile(join(folder, 'rows.pl'), { env: environment }, (e, text) => (e ? fail(e) : done(text.replace(/\t[\d.]+$/gm, '')))))));
  assert.deepEqual([new Set(same).size, asked().length], [1, 2]);
  assert.deepEqual(run({ PLUGIN_CLAUDE: 'false', PLUGIN_CODEX: 'false' }).rows, []);
  assert.deepEqual(readdirSync(join(work, 'data')).filter((name) => /\.\d+$|\.new$/.test(name)), [], '書きかけが残っていない');
  rmSync(work, { recursive: true, force: true });
});
