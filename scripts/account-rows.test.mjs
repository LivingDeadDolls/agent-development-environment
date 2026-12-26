// 本物の設定・認証情報を使わず、メニューと設定の子ページ、--account の指定を試す。mise run check:plugins
// 時間も測るには ACCOUNT_COUNT=32 mise run check:plugins（選択肢を 3 回。件数を変えて比べる）。
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, symlinkSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

function setup(t, plugin) {
  const home = mkdtempSync(join(tmpdir(), 'accounts-'));
  t.after(() => rmSync(home, { recursive: true, force: true }));
  const data = join(home, 'plugin data');
  mkdirSync(data);
  const calls = join(home, 'calls');
  writeFileSync(calls, '');
  // 聞かれた種類と設定ディレクトリを記録する。返事を指定しなければ、接続が切れたときと同じく、そのまま終える。
  const command = join(home, 'mock');
  writeFileSync(command, `#!/bin/sh
case $1 in
  app-server) while read -r line; do case $line in *rateLimits*) op=used; break ;; *'"id":2'*) op=who; break ;; esac; done ;;
  auth) op=who ;;
  -p) read -r line || exit 1; op=used ;;
  *) exit 1 ;;
esac
echo "$op:$CODEX_HOME$CLAUDE_CONFIG_DIR" >> "$HOME/calls"
case "$MOCK_LOGIN:$1:$op" in
  out:app-server:who) echo '{"id":2,"result":{"account":null}}' ;;
  in:app-server:who) echo '{"id":2,"result":{"account":{"email":"new@example.invalid","workspaceName":"Org","planType":"plus"}}}' ;;
  in:app-server:used) echo '{"id":2,"result":{"rateLimits":{"primary":{"windowDurationMins":300,"usedPercent":85}}}}' ;;
  out:auth:who) [ "$3" != --json ] || echo '{"loggedIn":false}' ;;
  in:auth:who) [ "$3" != --json ] || echo '{"loggedIn":true,"email":"new@example.invalid","orgName":"Org","subscriptionType":"plus"}' ;;
  in:*:used) echo '{"type":"control_response","response":{"response":{"rate_limits":{"limits":[{"kind":"session","percent":85,"severity":"warning"}]}}}}' ;;
  *) exit 1 ;;
esac
`, { mode: 0o755 });
  const env = {
    HOME: home, PATH: '/usr/bin:/bin:/usr/sbin:/sbin', TASK_PLUGIN_DATA: data, TASK_LANGUAGE: 'en',
    PLUGIN_COMMAND: command, PLUGIN_ACCOUNTS: '', PLUGIN_CONFIG_DIR: '', PLUGIN_USAGE: 'true',
  };
  const run = (script, ...args) => execFileSync(join('plugins', plugin, script), args, { env, encoding: 'utf8', timeout: 120000 });
  const keys = new Map();
  // 件数を増やしても、用意している間に最初の結果が古くならないよう、実際の cksum でまとめて計算する。
  const prepare = (dirs) => {
    const files = dirs.map((dir, i) => {
      const file = join(home, String(i));
      writeFileSync(file, dir);
      return file;
    });
    const sums = execFileSync('cksum', files, { encoding: 'utf8' }).split('\n');
    dirs.forEach((dir, i) => keys.set(dir, sums[i].split(' ')[0]));
  };
  const save = (dir, kind, text, age = 0) => {
    if (!keys.has(dir)) prepare([dir]);
    const file = join(data, `${kind}-${keys.get(dir)}`);
    writeFileSync(file, text);
    const time = Date.now() / 1000 - age;
    utimesSync(file, time, time);
    return file;
  };
  return {
    home, env, prepare, save, calls: () => readFileSync(calls, 'utf8').trim().split('\n').filter(Boolean).sort(),
    choices: () => run('choices.sh', 'config_dir'), page: () => run('account.sh'),
  };
}

// auth status は --text と --json の 2 回。
for (const [plugin, identityCalls] of [['codex', 1], ['claude', 2]]) {
  const whoCalls = (dir) => Array(identityCalls).fill(`who:${dir}`);

  test(`${plugin} では別名やリンクを区別し、選択肢だけは共通の枠を 1 つに絞る`, (t) => {
    const { home, env, save, calls, choices, page } = setup(t, plugin);
    const work = join(home, '仕事 = A');
    mkdirSync(work);
    symlinkSync(work, join(home, 'alias'));
    env.PLUGIN_ACCOUNTS = '名=~/仕事 = A, =, ~/alias, 重複=~/alias, relative';
    env.PLUGIN_CONFIG_DIR = work;
    // リンク先の時刻は古い。元の find と同じく、リンクの時刻で新しさを決める。
    const who = save(work, 'who', 'work@example.invalid\tOrg\tPro\n', 100001 * 60);
    renameSync(who, join(home, 'target'));
    symlinkSync(join(home, 'target'), who);
    save(work, 'used', '300:85:warning:\t10080:85:warning:\t10080:99:error:Model\n');
    save('', 'who', '');
    save('', 'used', '');
    save(join(home, 'alias'), 'who', '\t\t\tout\n');
    assert.equal(choices(), '~/仕事 = A\twork@example.invalid\t名\t5h=85=85% used=warning\n\tUsual sign-in\t\t\n~/alias\talias\t\t\n');
    env.TASK_LANGUAGE = 'ja';
    assert.equal(page(), [
      '~/仕事 = A\twork@example.invalid\t名\tOrg · Pro\tcurrent\trename remove\t5h=85=85% 使用済み=warning\t7d=85=85% 使用済み=warning\tModel=99=99% 使用済み=error',
      '\t普段のログイン\t\t\t\tuse rename\t',
      '~/alias\talias\t\tログインしていません\t\tuse rename remove\t',
    ].join('\n') + '\n');
    env.PLUGIN_CONFIG_DIR = '~/old';
    env.PLUGIN_USAGE = 'false';
    save(join(home, 'old'), 'who', '\t\t\tout\n');
    assert.equal(choices(), '~/仕事 = A\twork@example.invalid\t名\t\n\t普段のログイン\t\t\n~/alias\talias\t\t\n~/old\told\t\t\n');
    assert.deepEqual(calls(), []);
  });

  test(`${plugin} は期限を過ぎた分だけ聞き直し、失敗しても古い結果を期限内だけ出す`, (t) => {
    const { home, env, save, calls, choices } = setup(t, plugin);
    const dir = join(home, 'work');
    mkdirSync(dir);
    env.PLUGIN_ACCOUNTS = 'work=~/work, ~/missing';
    // 聞き直すのはログインが 2 分、使用量が 4 分。新しい側には実行時間の余裕を取る。
    save('', 'who', 'me@example.invalid\t\t\n', 121);
    save('', 'used', '300:0::\n', 210);
    save(dir, 'who', 'work@example.invalid\t\t\n', 90);
    save(dir, 'used', '300:30::\t10080:60::\n', 241);
    assert.equal(choices(), '\tme@example.invalid\t\t5h=0=0% used=\n~/work\twork@example.invalid\twork\t7d=60=60% used=\n~/missing\tmissing\t\t\n');
    assert.equal(existsSync(join(home, 'missing')), false);
    const first = [`used:${dir}`, ...whoCalls('')];
    assert.deepEqual(calls(), first);
    // 失敗時に表示できるのはログインが 100000 分、使用量が 60 分まで。
    save('', 'who', 'me@example.invalid\t\t\n', 100000 * 60 + 1);
    save('', 'used', '300:0::\n', 60 * 60 - 30);
    save(dir, 'who', 'work@example.invalid\t\t\n', 100000 * 60 - 30);
    save(dir, 'used', '300:30::\n', 60 * 60 + 1);
    assert.equal(choices(), '\tUsual sign-in\t\t5h=0=0% used=\n~/work\twork@example.invalid\twork\t\n~/missing\tmissing\t\t\n');
    assert.deepEqual(calls(), [...first, 'used:', `used:${dir}`, ...whoCalls(''), ...whoCalls(dir)].sort());
  });

  test(`${plugin} のログアウトと再ログインを反映し、従来の cksum で保存した内容を一覧でも読める`, (t) => {
    const { home, env, save, calls, choices, page } = setup(t, plugin);
    // cksum に長さを 2 バイトで渡す、255 バイトを超えるパス。結合文字の表記も変えない。
    const path = '東京🧪/'.repeat(24) + '仕事 e\u0301';
    const dir = join(home, path);
    mkdirSync(dir, { recursive: true });
    env.PLUGIN_ACCOUNTS = `名=~/${path}, =`;
    env.PLUGIN_CONFIG_DIR = dir;
    save('', 'who', '\t\t\tout\n');
    const who = save(dir, 'who', 'old@example.invalid\t\t\n', 180);
    const used = save(dir, 'used', '300:50::\n', 300);
    env.MOCK_LOGIN = 'out';
    assert.equal(choices(), `~/${path}\t名\t\t\n\tUsual sign-in\t\t\n`);
    assert.equal(readFileSync(who, 'utf8'), '\t\t\tout\n');
    assert.equal(readFileSync(used, 'utf8'), '300:50::\n');
    assert.deepEqual(calls(), whoCalls(dir));

    utimesSync(who, 0, 0);
    env.MOCK_LOGIN = 'in';
    const expected = `~/${path}\tnew@example.invalid\t名\t5h=85=85% used=warning\n\tUsual sign-in\t\t\n`;
    assert.equal(choices(), expected);
    assert.equal(readFileSync(who, 'utf8'), 'new@example.invalid\tOrg\tPlus\n');
    assert.equal(readFileSync(used, 'utf8'), '300:85:warning:\n');
    env.PERL_UNICODE = 'SDA';
    assert.equal(choices(), expected);
    env.TASK_LANGUAGE = 'ja';
    assert.equal(page(), `~/${path}\tnew@example.invalid\t名\tOrg · Plus\tcurrent\trename remove\t5h=85=85% 使用済み=warning\n\t普段のログイン\t\tログインしていません\t\tuse rename\t\n`);
    assert.deepEqual(calls(), [`used:${dir}`, ...whoCalls(dir), ...whoCalls(dir)]);
  });

  test(`${plugin} は消した結果だけ聞き直し、返事が無ければ空の結果を使う`, (t) => {
    const { home, env, save, calls, choices } = setup(t, plugin);
    const work = join(home, 'work');
    mkdirSync(work);
    env.PLUGIN_ACCOUNTS = 'work=~/work';
    save('', 'who', '\t\t\tout\n');
    save(work, 'who', 'a@example.invalid\t\t\n');
    const used = save(work, 'used', '300:50::\n');
    assert.match(choices(), /50% used/);
    rmSync(used);
    const expected = '\tUsual sign-in\t\t\n~/work\ta@example.invalid\twork\t\n';
    assert.equal(choices(), expected);
    assert.equal(choices(), expected);
    assert.deepEqual(calls(), [`used:${work}`]);
  });

  test(`${plugin} の保存済みアカウントの選択肢`, (t) => {
    const { home, env, prepare, save, calls, choices } = setup(t, plugin);
    const count = Number(process.env.ACCOUNT_COUNT ?? 8);
    const folders = Array.from({ length: count }, (_, i) => i ? `~/account-${i}` : '');
    env.PLUGIN_ACCOUNTS = folders.map((dir, i) => `A${i}=${dir}`).join(', ');
    prepare(folders.map((folder) => folder.replace('~', home)));
    const expected = folders.map((folder, i) => {
      const dir = folder.replace('~', home);
      save(dir, 'who', `a${i}@example.invalid\tOrg\tPro\n`);
      save(dir, 'used', '300:85:warning:\n');
      return `${folder}\ta${i}@example.invalid\tA${i}\t5h=85=85% used=warning\n`;
    }).join('');
    // 所要時間で合否を決めず、保存済みの一覧で 1 件ずつ外部コマンドを起動していないかを調べる。
    if (!process.env.ACCOUNT_COUNT) {
      for (const name of ['cksum', 'find']) {
        writeFileSync(join(home, name), `#!/bin/sh\necho ${name} >> "$HOME/calls"\nexec /usr/bin/${name} "$@"\n`, { mode: 0o755 });
      }
      env.PATH = `${home}:${env.PATH}`;
    }
    const times = [];
    for (let i = 0; i < (process.env.ACCOUNT_COUNT ? 3 : 1); i++) {
      const start = performance.now();
      const rows = choices();
      times.push(Math.round(performance.now() - start));
      assert.equal(rows, expected);
      assert.deepEqual(calls(), []);
    }
    if (process.env.ACCOUNT_COUNT) t.diagnostic(`${count} 件で ${times.join(', ')} ms`);
  });

  // start と resume が読み込むところまで。タブは開かない。
  const folder = (env, account) => execFileSync('/bin/sh', [
    '-euc', 'here=$(dirname "$0"); . "$here/accounts.sh"; printf "%s" "$PLUGIN_CONFIG_DIR"',
    join('plugins', plugin, 'start.sh'), '--account', account,
  ], { env, encoding: 'utf8', stdio: 'pipe', timeout: 120000 });

  test(`${plugin} の --account は名前を優先し、保存済みのメールは先頭の一致までまとめて調べる`, (t) => {
    const { home, env, save, calls } = setup(t, plugin);
    env.PLUGIN_ACCOUNTS = 'relative, ~/空, ~/外, ~/仕事 = a~b, =, 同名@example.invalid=~/末尾';
    env.PERL_UNICODE = 'SDA';
    save(join(home, '空'), 'who', '');
    save(join(home, '外'), 'who', '\t\t\tout\n');
    save(join(home, '仕事 = a~b'), 'who', '同名@example.invalid\tOrg\tPro\n');
    save('', 'who', 'usual@example.invalid\t\t\n');
    save(join(home, '末尾'), 'who', 'usual@example.invalid\t\t\n');
    // 設定名と一致すれば、先にあるメールが同じでもそちらを使わない。
    assert.equal(folder(env, '同名@example.invalid'), '~/末尾');
    env.PLUGIN_ACCOUNTS = env.PLUGIN_ACCOUNTS.replace('同名@example.invalid=', '');
    // キャッシュのある件数に比例して cksum を起動していないことも確かめる。
    writeFileSync(join(home, 'cksum'), '#!/bin/sh\necho cksum >> "$HOME/calls"\nexec /usr/bin/cksum "$@"\n', { mode: 0o755 });
    env.PATH = `${home}:${env.PATH}`;
    assert.equal(folder(env, '同名@example.invalid'), '~/仕事 = a~b');
    assert.equal(folder(env, 'usual@example.invalid'), '');
    assert.equal(folder(env, ''), '');
    assert.throws(() => folder(env, 'other@example.invalid'), /Account not found/);
    assert.deepEqual(calls(), []);
  });

  test(`${plugin} の --account は壊れた先頭行を選ばず、未保存の分だけ順に聞き、一致した後は触らない`, (t) => {
    const { home, env, save, calls } = setup(t, plugin);
    for (const name of ['first', 'later']) mkdirSync(join(home, name));
    env.PLUGIN_ACCOUNTS = '~/first, ~/work, ~/later';
    save('', 'who', 'work@example.invalid\t\t\nother@example.invalid\t\t\n');
    save(join(home, 'work'), 'who', 'work@example.invalid\t\t\n');
    const first = save(join(home, 'first'), 'who', '');
    rmSync(first);
    // 接続が切れた first には空の結果が残る。次は聞き直さない。
    assert.equal(folder(env, 'work@example.invalid'), '~/work');
    assert.equal(readFileSync(first, 'utf8'), '');
    assert.equal(folder(env, 'work@example.invalid'), '~/work');
    // macOS の cut は、後ろの欄に不正な UTF-8 があっても、その行を出さない。
    env.LC_ALL = 'en_US.UTF-8';
    save('', 'who', Buffer.from('work@example.invalid\t\xff\n', 'latin1'));
    assert.equal(folder(env, 'work@example.invalid'), '~/work');
    assert.equal(calls().length, identityCalls);
  });
}
