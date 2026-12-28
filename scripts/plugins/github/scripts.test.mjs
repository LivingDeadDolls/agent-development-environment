// GitHub のプラグインのスクリプト（Perl）を、偽の gh と偽のアプリの CLI で動かす。外には何も届かない
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { after, describe, test } from 'node:test';
import { askedOf, writtenTo } from './gh.mjs';
import { REPO } from './github.mjs';
import { plugin, world } from './world.mjs';

const worlds = [];
/** 試験ごとに、新しいひとそろい */
const fresh = (options) => {
  const one = world(options);
  worlds.push(one);
  return one;
};
after(() => worlds.forEach((one) => one.dispose()));

const create = (here, repository, more = {}) => ({ act: 'create', host: here.host, repo: here.repo, from: here.from, to: here.to, id: repository.id, head: here.head, base: 'main', oid: here.work.oid, title: '題', body: '本文 `x` "y"', draft: false, ...more });

describe('スクリプト', { concurrency: 4 }, () => {
test('今いるブランチの PR と、まだ送っていないコミットが分かる', async () => {
  const one = fresh();
  const { here, said, problem } = await one.load(0, 'side');
  const [pull] = said.data.repository.pullRequests.nodes;
  assert.deepEqual(one.told().filter(([, act]) => act === 'label'), [['task', 'label', '1', `#${pull.number}`]], 'タブの名前になる');
  assert.equal(problem, undefined);
  assert.deepEqual([here.host, here.repo, here.from, here.branch, here.head, here.to], ['github.com', REPO, REPO, 'fix/login', 'fix/login', 'origin']);
  assert.equal(said.data.repository.pullRequests.nodes[0].number, 12);
  assert.deepEqual(here.work.commits, [{ title: '戻り先を覚える', body: '前のページの URL を、クエリで渡す。' }, { title: '試験を足す', body: '' }]);
  assert.deepEqual([here.work.base, here.work.count, here.work.unsent, here.work.behind, here.work.tree.changed], ['main', 2, null, null, 0]);
  // 聞いたばかりのものは、聞き直さない。手元のことは、いつも今のもの
  writeFileSync(join(one.work.folder, 'b.txt'), '');
  assert.equal((await one.load(60, 'side')).here.work.tree.changed, 1);
  assert.equal((await one.load('kept', 'side')).said.data.viewer.login, 'example-aoi');
  const { tree, ...head } = (await one.load(0, 'head', 'origin', 'fix/login')).said;
  assert.deepEqual([head, tree.changed], [{ branch: 'fix/login', oid: here.work.oid, sent: null, confirm: true }, 1]);
  // 設定「プッシュ前に確認」
  assert.equal(JSON.parse((await one.run('load.pl', [60, 'side'], { more: { PLUGIN_CONFIRM_PUSH: 'false' } })).out).here.confirm, false);
  assert.equal(askedOf(one.gh).length, 1);
  assert.deepEqual(writtenTo(one.gh), [], '読むだけでは、何も書き込まない');
});

test('聞けない理由を見分け、前の返事があれば、それも渡す', async () => {
  const one = fresh();
  const why = async () => (await one.load(0, 'side')).problem?.kind;
  one.change((state) => (state.signedOut = true));
  assert.deepEqual((await one.load(0, 'side')).problem, { kind: 'signin', host: 'github.com', text: 'GitHub CLI（gh）でログインしていません（github.com）' });
  one.change((state) => Object.assign(state, { signedOut: false, expired: true }));
  assert.equal(await why(), 'expired');
  one.change((state) => Object.assign(state, { expired: false }));
  assert.equal(await why(), undefined);
  one.change((state) => (state.offline = true));
  const { problem, said } = await one.load(0, 'side');
  assert.deepEqual([problem.kind, said.data.viewer.login], ['offline', 'example-aoi']);
  assert.equal((await one.run('load.pl', [0, 'side'], { cwd: one.folder })).out, '{"problem":{"kind":"folder","text":"Git で管理していないフォルダです"}}');
  one.work.git('remote', 'remove', 'origin');
  assert.equal(await why(), 'remote');
  const gone = JSON.parse((await one.run('load.pl', [0, 'side'], { more: { PLUGIN_COMMAND: '/no/such/gh' } })).out).problem;
  assert.equal(gone.kind, 'remote', '場所が分からなければ、gh を探すまでもない');
  one.work.git('remote', 'add', 'origin', `https://github.com/${REPO}`);
  assert.equal(JSON.parse((await one.run('load.pl', [0, 'side'], { more: { PLUGIN_COMMAND: '/no/such/gh' } })).out).problem.kind, 'misplaced');
  assert.equal(JSON.parse((await one.run('load.pl', [0, 'side'], { more: { PLUGIN_COMMAND: '' } })).out).problem.kind, 'missing');
});

test('上限に当たったら、戻る時刻まで、もう聞かない', async () => {
  const one = fresh();
  const until = Math.floor(Date.now() / 1000) + 600;
  one.change((state) => (state.limited = until));
  for (let i = 0; i < 3; i++) assert.deepEqual([(await one.load(0, 'side')).problem.kind, (await one.load(0, 'side')).problem.until], ['limited', until]);
  assert.equal(askedOf(one.gh).length, 1);
  // 書き込みも、送らずに断る
  one.change((state) => (state.limited = null));
  assert.match((await one.write({ act: 'create', host: 'github.com' })).error, /./);
  assert.deepEqual(writtenTo(one.gh), []);
});

test('GitHub でないホストには、何も送らない', async () => {
  const one = fresh();
  one.work.git('remote', 'set-url', 'origin', 'https://gitlab.example.com/a/b.git');
  const { problem } = await one.load(0, 'side');
  assert.deepEqual([problem.kind, problem.host], ['host', 'gitlab.example.com']);
  assert.deepEqual(askedOf(one.gh).map(({ args }) => args[0]), ['auth'], 'ログインしてあるホストを、手元の gh に聞くだけ');
  // ログインしてある、企業向けの GitHub
  one.change((state) => (state.hosts = { 'ghe.example.com': [] }));
  one.work.git('remote', 'set-url', 'origin', 'git@ghe.example.com:a/b.git');
  const other = fresh();
  other.change((state) => (state.hosts = { 'ghe.example.com': [] }));
  other.work.git('remote', 'set-url', 'origin', 'https://ghe.example.com/a/b.git');
  assert.equal((await other.load(0, 'side')).problem.kind, 'gone');
  assert.ok(askedOf(other.gh).at(-1).args.includes('ghe.example.com'));
});

test('リモートの書き方が違っても、同じリポジトリと分かる', () => {
  const read = (url) => execFileSync('perl', ['-e', `require '${plugin}/common.pl'; print join ' ', repo_of(shift)`, url], { encoding: 'utf8', env: { PATH: '/usr/bin:/bin', TASK_PLUGIN_DATA: '/nowhere', HOME: '/nowhere' } });
  for (const url of ['https://github.com/a/b.git', 'https://github.com/a/b', 'https://github.com/a/b/', 'https://x:y@github.com/a/b.git', 'git@github.com:a/b.git', 'github.com:a/b', 'ssh://git@github.com/a/b.git', 'ssh://git@ssh.github.com:443/a/b.git', 'HTTPS://GitHub.com/a/b', 'git://github.com/a/b.git']) assert.equal(read(url), 'github.com a/b', url);
  for (const url of ['/srv/git/a/b.git', 'file:///srv/a/b.git', '../b', 'https://github.com/a', 'https://github.com/a/b/c', '']) assert.equal(read(url), '', url);
});

test('fork では、元のリポジトリに、自分の持ち主を付けて聞く', async () => {
  const one = fresh();
  one.work.git('remote', 'rename', 'origin', 'mine');
  one.work.git('remote', 'set-url', 'mine', 'https://github.com/example-aoi/web-app.git');
  one.work.git('remote', 'add', 'upstream', `https://github.com/${REPO}.git`);
  one.work.git('config', 'branch.fix/login.remote', 'mine');
  one.work.git('config', 'branch.fix/login.merge', 'refs/heads/fix/login');
  const { here } = await one.load(0, 'side');
  assert.deepEqual([here.repo, here.remote, here.to, here.from], [REPO, 'upstream', 'mine', 'example-aoi/web-app']);
  // gh pr checkout で取り出した、送り先の無いもの
  one.work.git('config', 'branch.fix/login.merge', 'refs/pull/11/head');
  assert.equal((await one.load(0, 'side')).said.data.repository.pullRequest.number, 11);
});

test('元のリポジトリの main から作っただけのブランチは、書き込めない元ではなく、自分の fork に送る', async () => {
  const one = fresh();
  one.work.git('remote', 'set-url', 'origin', 'https://github.com/example-aoi/web-app.git');
  one.work.git('remote', 'add', 'upstream', `https://github.com/${REPO}.git`);
  one.work.git('update-ref', 'refs/remotes/upstream/main', 'main');
  one.work.git('branch', '-u', 'upstream/main');
  const { here } = await one.load(0, 'side');
  assert.deepEqual([here.repo, here.to, here.from, here.head], [REPO, 'origin', 'example-aoi/web-app', 'fix/login']);
});

test('一部だけ取れなかった返事は、取れた分を出す。混み合っているときは、少し待つ', async () => {
  const one = fresh();
  one.change((state) => (state.partly = true));
  for (const words of [['side'], ['pull', 'github.com', REPO, 12], ['issue', 'github.com', REPO, 7], ['search', 'github.com', 'is:pr', '', REPO]]) {
    const { said, problem } = await one.load(0, ...words);
    assert.deepEqual([problem, !!said?.data], [undefined, true], words[0]);
  }
  one.change((state) => Object.assign(state, { partly: false, broken: 502 }));
  const { problem } = await one.load(0, 'side');
  assert.deepEqual([problem.kind, problem.until > Date.now() / 1000 + 30], ['busy', true]);
});

test('main から作っただけのブランチは、上流が main でも、main に送らない', async () => {
  const one = fresh();
  one.work.git('config', 'push.default', 'upstream');
  one.work.git('branch', '-u', 'origin/main');
  assert.equal((await one.load(0, 'side')).here.head, 'fix/login');
});

test('PR を作ると、先に 1 度だけ送り、見せたとおりの中身が書き込まれる', async () => {
  const one = fresh();
  one.change((state) => (state.pulls = []));
  const { here, said } = await one.load(0, 'side');
  for (const name of ['draft', 'handed']) await one.run('keep.pl', [`${name}-${here.place}`, JSON.stringify({ title: '途中', at: 1 })]);
  const { code, out, error } = await one.write(create(here, said.data.repository));
  assert.equal(error, '');
  assert.deepEqual([code, JSON.parse(out).number], [0, 8]);
  assert.deepEqual(writtenTo(one.gh), [['createPullRequest', { repositoryId: 'R_1', baseRefName: 'main', headRefName: 'fix/login', title: '題', body: '本文 `x` "y"', draft: false }]]);
  assert.equal(execFileSync('git', ['-C', one.work.bare, 'rev-parse', 'fix/login'], { encoding: 'utf8' }).trim(), here.work.oid);
  assert.equal(one.work.git('rev-parse', '--abbrev-ref', '@{upstream}'), 'origin/fix/login', 'git push -u と同じ');
  // 書いた後は、前の返事を見せない。下書きも残さない
  const next = await one.load(600, 'side');
  assert.deepEqual([next.said.data.repository.pullRequests.nodes[0].number, next.here.work.unsent], [8, 0]);
  assert.equal((await one.run('draft.pl')).out, '');
});

test('見せた後にコミットか送り先が変わっていたら、送らず、作らない', async () => {
  const one = fresh();
  const { here, said } = await one.load(0, 'side');
  one.work.git('remote', 'add', 'other', 'https://github.com/example-aoi/web-app.git');
  one.work.git('config', 'branch.fix/login.pushRemote', 'other');
  assert.equal((await one.write(create(here, said.data.repository))).code, 1);
  one.work.git('config', '--unset', 'branch.fix/login.pushRemote');
  one.work.commit('エージェントの続き');
  const { code, error } = await one.write(create(here, said.data.repository));
  assert.deepEqual([code, error], [1, '表示した後に、ブランチかコミットが変わりました。内容を確認して、もう一度お試しください']);
  assert.deepEqual(writtenTo(one.gh), []);
  assert.throws(() => execFileSync('git', ['-C', one.work.bare, 'rev-parse', '-q', '--verify', 'fix/login'], { stdio: 'pipe' }));
});

test('送る間にエージェントがコミットしても、見せたコミットまでだけを送る', async () => {
  const one = fresh();
  const { here, said } = await one.load(0, 'side');
  // ログインシェルが立ち上がる間に、コミットが増える
  const shell = join(one.folder, 'slow-shell');
  writeFileSync(shell, `#!/bin/sh\ncd '${one.work.folder}' && git -c user.name=t -c user.email=t@example.com -c commit.gpgsign=false commit -q --allow-empty -m 途中\nexec /bin/sh -c "$2"\n`, { mode: 0o755 });
  const { error } = await one.run('write.pl', [JSON.stringify(create(here, said.data.repository))], { more: { SHELL: shell } });
  assert.equal(error, '');
  assert.notEqual(one.work.git('rev-parse', 'HEAD'), here.work.oid);
  assert.equal(execFileSync('git', ['-C', one.work.bare, 'rev-parse', 'fix/login'], { encoding: 'utf8' }).trim(), here.work.oid);
});

test('送れなければ作らない。送った後に作れなければ、そう伝えて、下書きを残す', async () => {
  const one = fresh();
  one.change((state) => Object.assign(state, { pulls: [], refuse: 'A pull request already exists' }));
  const { here, said } = await one.load(0, 'side');
  // 送る前に動くもの（pre-push）が断った
  writeFileSync(join(one.work.folder, '.git/hooks/pre-push'), '#!/bin/sh\necho 試験が落ちた >&2\nexit 1\n', { mode: 0o755 });
  const stopped = await one.write(create(here, said.data.repository));
  assert.match(stopped.error, /^プッシュできませんでした。PR は作成していません\n[^]*試験が落ちた/);
  assert.deepEqual(writtenTo(one.gh), []);
  writeFileSync(join(one.work.folder, '.git/hooks/pre-push'), '#!/bin/sh\nexit 0\n', { mode: 0o755 });
  await one.run('keep.pl', [`draft-${here.place}`, JSON.stringify({ title: '途中', at: 1 })]);
  const { error } = await one.write(create(here, said.data.repository));
  assert.match(error, /^プッシュは完了しましたが、PR を作成できませんでした\n[^]*A pull request already exists/);
  assert.equal(JSON.parse((await one.run('draft.pl')).out).title, '途中');
});

/** 見せたものを、そのまま頼む */
const ask = (act, { work, ...here }, more = {}) => ({ act, ...here, oid: work.oid, seen: work.tree.seen, ...more });

test('コミットは、ステージしたものがあればそれだけ、無ければ全部。見せた後に変わっていたら断る', async () => {
  const one = fresh();
  for (const [key, value] of [['user.name', 't'], ['user.email', 't@example.com'], ['commit.gpgsign', 'false']]) one.work.git('config', key, value);
  const here = async () => (await one.load(0, 'side')).here;
  const refused = async (what) => (await one.write(what)).error;
  assert.equal(await refused(ask('commit', await here(), { message: 'x' })), 'コミットする変更がありません');
  mkdirSync(join(one.work.folder, 'new'));
  for (const name of ['a.txt', 'new/b.txt', 'new/c.txt']) writeFileSync(join(one.work.folder, name), '変更');
  const before = await here();
  assert.deepEqual([before.work.tree.changed, before.work.tree.staged], [3, 0]);
  one.work.git('add', 'new/b.txt');
  assert.match(await refused(ask('commit', before, { message: 'x' })), /^表示した後に/);
  const staged = await here();
  assert.deepEqual([staged.work.tree.changed, staged.work.tree.staged], [3, 1]);
  assert.equal((await one.write(ask('commit', staged, { message: '# 見出し\n\n本文 `x`\n' }))).error, '');
  assert.equal(one.work.git('log', '-1', '--format=%B'), '# 見出し\n\n本文 `x`');
  assert.equal(one.work.git('show', '--name-only', '--format='), 'new/b.txt');
  // 前の様子で頼んでも、コミットは増えない
  assert.match(await refused(ask('commit', staged, { message: 'x' })), /^表示した後に/);
  // コミットの前に動くもの（pre-commit）が断った
  writeFileSync(join(one.work.folder, '.git/hooks/pre-commit'), '#!/bin/sh\necho 整形していない >&2\nexit 1\n', { mode: 0o755 });
  assert.match(await refused(ask('commit', await here(), { message: 'x' })), /^コミットできませんでした\n[^]*整形していない/);
  rmSync(join(one.work.folder, '.git/hooks/pre-commit'));
  assert.equal((await one.write(ask('commit', await here(), { message: '全部' }))).error, '');
  assert.equal((await here()).work.tree.changed, 0);
  assert.deepEqual(writtenTo(one.gh), []);
});

test('プッシュは、見せたコミットだけを送る。PR は作らない', async () => {
  const one = fresh();
  const { here } = await one.load(0, 'side');
  one.work.commit('エージェントの続き');
  assert.match((await one.write(ask('push', here))).error, /^表示した後に/);
  const next = (await one.load(0, 'side')).here;
  assert.equal((await one.write(ask('push', next))).error, '');
  const after = (await one.load(0, 'side')).here;
  assert.deepEqual([after.work.unsent, after.work.sent], [0, next.work.oid]);
  one.work.commit('もう 1 つ');
  writeFileSync(join(one.work.folder, '.git/hooks/pre-push'), '#!/bin/sh\nexit 1\n', { mode: 0o755 });
  assert.match((await one.write(ask('push', (await one.load(0, 'side')).here))).error, /^プッシュできませんでした/);
  assert.deepEqual(writtenTo(one.gh), []);
});

/** アカウントを試す。設定は、偽のアプリの CLI ではなく、ここに覚える */
function accounts(t, options) {
  const one = fresh(options);
  const bin = join(one.folder, 'bin');
  mkdirSync(bin);
  // 本物のクリップボードとブラウザーに触れない
  writeFileSync(join(bin, 'pbcopy'), '#!/bin/sh\ncat >> "$HOME/copied"\n', { mode: 0o755 });
  writeFileSync(join(bin, 'open'), '#!/bin/sh\nprintf %s "$1" >> "$HOME/opened"\n', { mode: 0o755 });
  const kept = join(one.folder, 'config');
  mkdirSync(kept);
  writeFileSync(join(bin, 'cli'), `#!/bin/sh
case "$1 $2" in
  "config list") for key in accounts config_dir; do printf 'plugins.github.%s\\t%s\\n' $key "$(cat '${kept}'/$key 2> /dev/null)"; done ;;
  "config set") printf %s "$5" > '${kept}'/"\${3##*.}" ;;
esac
`, { mode: 0o755 });
  const setting = (name) => (existsSync(join(kept, name)) ? readFileSync(join(kept, name), 'utf8') : '');
  const set = (name, value) => writeFileSync(join(kept, name), value);
  const run = async (...words) => one.run('account.pl', words, { more: { PATH: `${bin}:${one.env.PATH}`, TASK_CLI: join(bin, 'cli'), PLUGIN_ACCOUNTS: setting('accounts'), PLUGIN_CONFIG_DIR: setting('config_dir') } });
  const rows = async (...words) => (await run(...words)).out.split('\n').filter(Boolean).map((line) => line.split('\t'));
  const read = (name) => (existsSync(join(one.folder, name)) ? readFileSync(join(one.folder, name), 'utf8') : '');
  return { one, run, rows, set, setting, read, added: () => (existsSync(join(one.folder, 'data/accounts')) ? readdirSync(join(one.folder, 'data/accounts')) : []) };
}

test('アカウントを、ログインして足し、切り替え、名前を付け、並べ替え、外す', async (t) => {
  const { one, run, rows, setting, read, added } = accounts(t);
  assert.deepEqual(await rows(), [['', 'example-aoi', '', '', 'current', 'rename']]);
  assert.equal((await run('add')).error, '');
  assert.deepEqual([read('copied'), read('opened'), added().length], ['AB12-CD34', 'https://github.com/login/device', 1]);
  const folder = `~/data/accounts/${added()[0]}`;
  assert.deepEqual(await rows(), [['', 'example-aoi', '', '', 'current', 'rename'], [folder, 'example-new', '', '', '', 'use rename remove']]);
  await run('use', folder);
  assert.equal((await run('rename', folder, ' 仕事\t用 ')).error, '');
  assert.deepEqual([setting('config_dir'), setting('accounts')], [folder, `仕事 用=${folder}`]);
  for (const name of ['a,b', 'a=b', '~a', '/a']) assert.match((await run('rename', '', name)).error, /使えません/, name);
  assert.match((await run('rename', '', '仕事 用')).error, /^同じ名前のアカウントがあります/);
  await run('move', '', '2');
  assert.equal(setting('accounts'), `仕事 用=${folder}, =`);
  assert.deepEqual(await rows(), [[folder, 'example-new', '仕事 用', '', 'current', 'rename remove'], ['', 'example-aoi', '', '', '', 'use rename']]);
  assert.deepEqual(await rows('config_dir'), [[folder, 'example-new', '仕事 用'], ['', 'example-aoi', '']]);
  // 選んだアカウントで、GitHub に聞く
  assert.equal(askedOf(one.gh).every(({ args }) => args[0] === 'auth'), true);
  // 使っていたものを外すと、普段のログインに戻る。フォルダは残る
  await run('remove', folder);
  assert.deepEqual([setting('config_dir'), setting('accounts'), added().length], ['', '', 1]);
});

test('アカウントの追加は、途中でやめても、失敗しても、何も残さない', async (t) => {
  const { one, run, rows, read, added } = accounts(t);
  one.change((state) => (state.hold = true));
  const adding = run('add');
  while (!read('opened')) await new Promise((done) => setTimeout(done, 50));
  await run('cancel');
  assert.deepEqual([(await adding).code, added()], [0, []]);
  one.change((state) => Object.assign(state, { hold: false, refuse: 'expired_token' }));
  const { code, error } = await run('add');
  assert.equal(code, 1);
  assert.match(error, /^ログインできませんでした。もう一度お試しください\n[^]*expired_token/);
  assert.deepEqual([added(), (await rows()).length], [[], 1]);
});

test('前の版で「gh の設定フォルダ」に書いたものも並び、切り替えても残る。読めない項目は消さない', async (t) => {
  const { one, run, rows, set, setting } = accounts(t);
  mkdirSync(join(one.folder, 'gh-work'));
  set('config_dir', '~/gh-work');
  set('accounts', 'relative, 自宅=~/gone');
  assert.deepEqual(await rows(), [['', 'example-aoi', '', '', '', 'use rename'], ['~/gone', '自宅', '', 'ログインしていません', '', 'use rename remove'], ['~/gh-work', 'gh-work', '', 'ログインしていません', 'current', 'rename remove']]);
  assert.equal(existsSync(join(one.folder, 'gone')), false);
  await run('use', '');
  assert.deepEqual([setting('config_dir'), setting('accounts')], ['', '自宅=~/gone, ~/gh-work, relative']);
});

test('ログインの期限切れは、アカウントの一覧で分かる', async (t) => {
  const { one, rows } = accounts(t);
  one.change((state) => (state.expired = true));
  assert.deepEqual(await rows(), [['', 'example-aoi', '', 'ログインの有効期限が切れています', 'current', 'rename']]);
});

test('エージェントは下書きを渡せるが、作ることはできない', async () => {
  const one = fresh();
  const { code, out } = await one.run('draft.pl', ['題', '本文\n2 行目', '--base', 'develop', '--draft']);
  assert.equal(code, 0);
  assert.match(out, /利用者が内容を確認して押すと作成されます/);
  const { at, ...draft } = JSON.parse((await one.run('draft.pl')).out);
  assert.deepEqual(draft, { title: '題', body: '本文\n2 行目', base: 'develop', draft: true });
  assert.ok(Math.abs(at - Date.now() / 1000) < 60);
  // 知らせるだけで、サイドパネルは切り替えない（ほかのタスクで打っている途中かもしれない）
  assert.deepEqual(one.told(), [['notice', 'show', 'PR の下書きができました', '--detail', '題', '--task', '1']]);
  // 利用者が書いているものは、上書きしない
  const { here } = await one.load(0, 'side');
  await one.run('keep.pl', [`draft-${here.place}`, JSON.stringify({ title: '利用者の題', at: 1 })]);
  await one.run('draft.pl', ['新しい題', '本文']);
  const read = async (name) => JSON.parse((await one.run('keep.pl', [`${name}-${here.place}`])).out).title;
  assert.deepEqual([JSON.parse((await one.run('draft.pl')).out).title, await read('draft'), await read('handed')], ['利用者の題', '利用者の題', '新しい題']);
  assert.deepEqual((await one.run('draft.pl', ['題だけ'])).error, '使い方: draft <タイトル> <説明> [--base <マージ先>] [--draft]');
  assert.deepEqual(writtenTo(one.gh), []);
});

test('落ちたジョブは、落ちたステップの、最後のエラーまでを出す', async () => {
  const one = fresh();
  const { said, problem } = await one.load(0, 'log', 'github.com', REPO, 9001);
  assert.equal(problem, undefined);
  assert.equal(said.step, 'npm test');
  assert.deepEqual(said.lines.map(({ text, error }) => (error ? `! ${text}` : text)), ['Run npm test', 'npm test', '✔ カートへ戻る (12ms)', '✖ 外のサイトには戻らない (3ms)', '! AssertionError: "https://evil.example.com" !== "/"', '! Process completed with exit code 1.']);
  assert.equal((await one.load(0, 'log', 'github.com', REPO, '1; rm')).problem.kind, 'gone');
});

test('一覧は、いくつものリポジトリを、まとめて聞く', async () => {
  const one = fresh();
  assert.deepEqual((await one.load(0, 'repos')).said, [{ project: 1, name: 'web-app', host: 'github.com', repo: REPO }]);
  const { said } = await one.load(0, 'search', 'github.com', 'is:pr is:open', '', REPO, 'example/api');
  assert.equal(said.data.search.issueCount, 3);
  // 空白で並べると「全部」の意味になり、何も見つからない
  assert.equal(askedOf(one.gh).at(-1).variables.words, `(repo:${REPO} OR repo:example/api) is:pr is:open`);
  // マージできるかの計算は重く、40 件も頼むと 10 秒かかり、GitHub が 502 を返すこともある
  assert.doesNotMatch(askedOf(one.gh).at(-1).query, /mergeStateStatus|mergeable|latestOpinionatedReviews/);
});

test('Issue を、題の言葉か番号で探して、タスクに紐付ける。GitHub には何も書かない', async () => {
  const one = fresh({ answers: { 'task list': [{ id: 1 }, { id: 2 }] } });
  const list = async (words) => (await one.run('issues.pl', ['list', words])).out.split('\n').filter(Boolean).map((line) => line.split('\t'));
  const url = `https://github.com/${REPO}/issues/7`;
  const seven = [url, 'ログインすると、いつもトップページに戻る', '#7'];
  const all = await list('');
  assert.ok(all.length > 1);
  assert.deepEqual([all[0], await list('ログイン'), await list('#7'), await list(' 7 '), await list('999')], [seven, [seven], [seven], [seven], []]);
  // URL は、どのリポジトリのものでも、プロジェクトが GitHub のものでなくても
  assert.deepEqual([await list(` ${url}#issuecomment-1 `), await list(`https://github.com/${REPO}/issues/999`)], [[seven], []]);
  const outside = await one.run('issues.pl', ['list', url], { cwd: one.folder });
  assert.equal(outside.out, `${url}\t${seven[1]}\t${REPO}#7\n`);
  assert.deepEqual(await list('https://github.com/example/issues-only/issues/3'), []);
  assert.deepEqual((({ owner, name, number }) => [owner, name, number])(askedOf(one.gh).at(-1).variables), ['example', 'issues-only', 3]);
  const before = askedOf(one.gh).filter(({ query }) => query).length;
  assert.equal((await one.run('issues.pl', ['list', 'https://evil.example.com/a/b/issues/1'])).code, 1);
  assert.equal(askedOf(one.gh).filter(({ query }) => query).length, before, 'ログインしていないホストには、聞かない');
  await list('repo:other/x "a');
  assert.equal(askedOf(one.gh).at(-1).variables.words, `repo:${REPO} is:issue is:open sort:updated-desc "repo:other/x" a in:title`, '打った言葉を、検索の条件にしない');
  const links = async () => (await one.load(0, 'side')).here.links;
  const link = (act, task, ...words) => one.run('issues.pl', [act, ...words], { more: { TASK_ID: task } });
  assert.deepEqual(await links(), []);
  for (const task of ['1', '1', '2', '3']) assert.equal((await link('link', task, url, seven[1])).code, 0);
  assert.deepEqual(await links(), [{ view: 'issue', host: 'github.com', repo: REPO, number: 7, title: seven[1] }], '2 回頼んでも、1 つ');
  // 番号は、タスクに付ける（タブの名前になる）
  const labels = () => one.told().filter((words) => words.slice(0, 2).join(' ') === 'task label').map((words) => words.slice(2).join(' '));
  assert.ok(labels().includes('1 #7'));
  await link('unlink', '1', url);
  assert.equal(labels().at(-1), '1 ');
  assert.deepEqual(await links(), []);
  assert.deepEqual(Object.keys(JSON.parse(readFileSync(join(one.folder, 'data/links.json'), 'utf8'))), ['1', '2'], 'もう無いタスクのものは、残さない');
  assert.equal((await link('link', '1', 'file:///etc/hosts', 'x')).code, 1);
  assert.deepEqual(writtenTo(one.gh), []);
  // 聞けない理由は、そのまま出す
  one.change((state) => (state.offline = true));
  const refused = await one.run('issues.pl', ['list', '']);
  assert.ok(refused.code === 1 && refused.error, refused.error);
});

test('新しいタスクの Issue だけ、プロジェクトで指定したリポジトリを探す', async () => {
  const one = fresh({ settings: { PLUGIN_ISSUE_REPO: ` ${REPO} ` } });
  one.work.git('remote', 'set-url', 'origin', 'https://github.com/example/code.git');
  const list = (words, repo, cwd) => one.run('issues.pl', ['list', words], { cwd, more: repo === undefined ? {} : { PLUGIN_ISSUE_REPO: repo } });
  const seven = `https://github.com/${REPO}/issues/7\tログインすると、いつもトップページに戻る\t${REPO}#7\n`;
  assert.ok((await list('')).out.startsWith(seven));
  assert.equal(askedOf(one.gh).at(-1).variables.words.trim(), `repo:${REPO} is:issue is:open sort:updated-desc`);
  assert.equal((await list('ログイン', `https://github.com/${REPO}/`)).out, seven);
  assert.equal(askedOf(one.gh).at(-1).variables.words, `repo:${REPO} is:issue is:open sort:updated-desc ログイン in:title`);
  assert.equal((await list('#7')).out, seven);
  assert.equal((await list('7', REPO, one.folder)).out, seven, 'リモートのないフォルダでも指定できる');
  await list('https://github.com/example/code/issues/7');
  assert.equal(askedOf(one.gh).at(-1).variables.name, 'code', '直接入力した Issue の URL を優先する');
  await list('', '  ');
  assert.match(askedOf(one.gh).at(-1).variables.words, /^repo:example\/code /);
  assert.equal((await one.load(0, 'side')).here.repo, 'example/code', 'PR は元のリポジトリのまま');
  const queries = () => askedOf(one.gh).filter(({ query }) => query).length;
  const before = queries();
  assert.match((await list('', 'example/code OR repo:example/other')).error, /Issue の検索先/);
  assert.match((await list('', 'https://github.com/example/.git')).error, /Issue の検索先/);
  assert.equal((await list('7', 'https://unknown.example.com/a/b')).code, 1);
  one.work.git('remote', 'set-url', 'origin', 'https://unknown.example.com/example/code.git');
  assert.equal((await list('7')).code, 1, '今いるホストにログインしていないときは github.com に転送しない');
  assert.equal(queries(), before, '書式が違うときやログインしていないホストには問い合わせない');
  assert.deepEqual(writtenTo(one.gh), []);
});

test('番号と URL から、PR か Issue のタブを開く。もう開いていれば、それを前に出す', async () => {
  const data = { view: 'pull', host: 'github.com', repo: REPO, number: 12, title: '#12 前の題' };
  const one = fresh({ answers: { 'tab list': [{ tab: '1.4', kind: 'github.main', data }, { tab: '1.5', kind: 'terminal', data: null }] } });
  assert.equal((await one.run('open.pl', [12])).out, '1.4\n');
  assert.deepEqual(one.told().at(-1), ['tab', 'focus', '1.4']);
  await one.run('open.pl', [`https://github.com/${REPO}/issues/7#issuecomment-1`]);
  assert.deepEqual(one.told().slice(-2), [['tab', 'open', '--task', '1', '--kind', 'github.main', '--data', JSON.stringify({ host: 'github.com', number: 7, repo: REPO, view: 'issue' })], ['tab', 'focus', '1.9']]);
  // 中のターミナルから呼ばれたら、使っているタブを前に出したままにする
  await one.run('open.pl', [], { more: { TASK_TAB: '1.1' } });
  assert.deepEqual(one.told().at(-1), ['tab', 'open', '--task', '1', '--kind', 'github.main', '--data', '{"view":"list"}']);
  assert.match((await one.run('open.pl', ['file:///etc/hosts'])).error, /^使い方/);
});

test('ブラウザーで開くのは、http と https だけ', async () => {
  const one = fresh();
  for (const url of ['file:///etc/hosts', 'javascript:alert(1)', '-a Calculator', 'x-apple.systempreferences:', '', 'https://a b']) assert.equal((await one.run('browse.pl', [url])).code, 1, url);
});

test('画像は、GitHub が配るものだけを読む', async () => {
  const one = fresh();
  assert.equal((await one.run('media.pl', ['https://evil.example.com/a.png', 'http://camo.githubusercontent.com/a', 'https://githubusercontent.com.evil.example.com/a', 'file:///etc/hosts', 'https://evilgithubusercontent.com/a'])).out, '[null,null,null,null,null]');
});

test('ログインは、新しいタブの gh に任せる', async () => {
  const one = fresh({ settings: { PLUGIN_CONFIG_DIR: '~/gh work' } });
  await one.run('signin.pl', ['refresh', 'github.com; rm -rf ~']);
  const sent = one.told().at(-1);
  assert.deepEqual(sent.slice(0, 5), ['tab', 'send', '1.9', '--enter', '--']);
  assert.equal(sent[5], `GH_CONFIG_DIR='${one.folder}/gh work' '${one.gh}/gh' 'auth' 'refresh' '--scopes' 'project,read:org' '--hostname' 'github.com'`);
});

test('GitHub に書き込むのは write.pl だけで、ページからだけ動く', () => {
  const manifest = readFileSync(join(plugin, 'plugin.toml'), 'utf8');
  const commands = manifest.split('[[commands]]').slice(1).map((text) => ({ run: /run = "\.\/(.+?)"/.exec(text)[1], alone: /^page_only = true$/m.test(text) }));
  assert.ok(commands.find(({ run }) => run === 'write.pl').alone);
  const files = readdirSync(plugin, { recursive: true }).map(String).filter((name) => /\.(pl|graphql|js)$/.test(name) && !name.startsWith('page/vendor/'));
  const writing = files.filter((name) => /\bmutation\b|--method|\s-X\b|'(?:pr|issue|run)', *'(?:create|merge|close|comment|edit|review|rerun)'/.test(readFileSync(join(plugin, name), 'utf8')));
  assert.deepEqual(writing, ['write.pl']);
  // 実行できる印が無いと、動かない
  for (const { run } of commands) assert.ok(statSync(join(plugin, run)).mode & 0o100, run);
});
});
