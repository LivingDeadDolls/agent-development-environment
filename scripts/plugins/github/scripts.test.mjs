// GitHub のプラグインのスクリプト（Perl）を、偽の gh と偽のアプリの CLI で動かす。外には何も届かない
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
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
  assert.equal(problem, undefined);
  assert.deepEqual([here.host, here.repo, here.from, here.branch, here.head, here.to], ['github.com', REPO, REPO, 'fix/login', 'fix/login', 'origin']);
  assert.equal(said.data.repository.pullRequests.nodes[0].number, 12);
  assert.deepEqual(here.work.commits, [{ title: '戻り先を覚える', body: '前のページの URL を、クエリで渡す。' }, { title: '試験を足す', body: '' }]);
  assert.deepEqual([here.work.base, here.work.count, here.work.unsent, here.work.behind, here.work.changed], ['main', 2, null, null, 0]);
  // 聞いたばかりのものは、聞き直さない。手元のことは、いつも今のもの
  writeFileSync(join(one.work.folder, 'b.txt'), '');
  assert.equal((await one.load(60, 'side')).here.work.changed, 1);
  assert.equal((await one.load('kept', 'side')).said.data.viewer.login, 'example-aoi');
  assert.deepEqual((await one.load(0, 'head')).said, { branch: 'fix/login', oid: here.work.oid });
  assert.equal(askedOf(one.gh).length, 1);
  assert.deepEqual(writtenTo(one.gh), [], '読むだけでは、何も書き込まない');
});

test('聞けない理由を見分け、前の返事があれば、それも渡す', async () => {
  const one = fresh();
  const why = async () => (await one.load(0, 'side')).problem?.kind;
  one.change((state) => (state.signedOut = true));
  assert.deepEqual((await one.load(0, 'side')).problem, { kind: 'signin', host: 'github.com', text: 'GitHub CLI（gh）でサインインしていません（github.com）' });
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
  assert.deepEqual(askedOf(one.gh).map(({ args }) => args[0]), ['auth'], 'サインインしてあるホストを、手元の gh に聞くだけ');
  // サインインしてある、企業向けの GitHub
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

test('サインインは、新しいタブの gh に任せる', async () => {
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
