// Issue の作成と操作・ラベルなどの変更・画像・タスクを始めること。偽の gh と偽のアプリの CLI で動かし、外には何も届かない
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { after, describe, test } from 'node:test';
import { askedOf, gitHub, writtenTo } from './gh.mjs';
import { REPO } from './github.mjs';
import { repository, world } from './world.mjs';

const worlds = [];
const fresh = (options) => {
  const one = world(options);
  worlds.push(one);
  /** 書き込みを頼み、届いたものだけを返す */
  one.send = async (act, fields) => {
    const before = writtenTo(one.gh).length;
    const { code, out, error } = await one.write({ act, host: 'github.com', repo: REPO, ...fields });
    return { code, error, said: code ? null : JSON.parse(out), sent: writtenTo(one.gh).slice(before) };
  };
  return one;
};
after(() => worlds.forEach((one) => one.dispose()));
const bug = { id: 'LA_bug', name: 'bug' };
const person = (name) => ({ id: `U_${name}`, name });
const team = { id: 'T_web', name: 'web-team', team: true };

describe('Issue とタスク', { concurrency: 4 }, () => {
test('ラベル・担当・レビューを頼む人は、足したものと外したものだけを送る', async () => {
  const one = fresh();
  for (const [fields, wanted] of [
    [{ kind: 'labels', add: [bug], drop: [] }, [['addLabelsToLabelable', { labelableId: 'PR_12', labelIds: ['LA_bug'] }]]],
    [{ kind: 'labels', add: [], drop: [bug] }, [['removeLabelsFromLabelable', { labelableId: 'PR_12', labelIds: ['LA_bug'] }]]],
    [{ kind: 'assignees', add: [person('example-mio')], drop: [person('example-aoi')] }, [['addAssigneesToAssignable', { assignableId: 'PR_12', assigneeIds: ['U_example-mio'] }], ['removeAssigneesFromAssignable', { assignableId: 'PR_12', assigneeIds: ['U_example-aoi'] }]]],
    [{ kind: 'reviewers', add: [person('example-mio'), team], drop: [] }, [['requestReviews', { pullRequestId: 'PR_12', userIds: ['U_example-mio'], teamIds: ['T_web'], union: true }]]],
    [{ kind: 'reviewers', add: [], drop: [person('example-mio'), team] }, [[`DELETE repos/${REPO}/pulls/12/requested_reviewers`, { reviewers: ['example-mio'], team_reviewers: ['web-team'] }]]],
  ]) assert.deepEqual((await one.send('set', { id: 'PR_12', number: 12, ...fields })).sent, wanted);
  // REST の道に、細工した名前を入れない
  for (const fields of [{ repo: 'a/b/../../c' }, { number: '12/../x' }]) assert.deepEqual((await one.send('set', { id: 'PR_12', number: 12, kind: 'reviewers', add: [], drop: [team], ...fields })).sent, []);
  const { said } = await one.load(0, 'choices', 'github.com', REPO, 'reviewers', 'web');
  assert.deepEqual([said.data.repository.assignableUsers.nodes.length, said.data.organization.teams.nodes[0].slug, said.data.repository.labels], [0, 'web-team', undefined]);
});

test('Issue を作る・理由を付けて閉じる・開き直す', async () => {
  const one = fresh();
  const made = await one.send('issue', { id: 'R_1', title: '題', body: '本文 `x`', labels: ['LA_bug'], assignees: ['U_example-aoi'] });
  assert.deepEqual([made.said.number, made.sent], [13, [['createIssue', { repositoryId: 'R_1', title: '題', body: '本文 `x`', labelIds: ['LA_bug'], assigneeIds: ['U_example-aoi'] }]]]);
  assert.deepEqual((await one.send('close-issue', { id: 'I_7', reason: 'NOT_PLANNED' })).sent, [['closeIssue', { issueId: 'I_7', stateReason: 'NOT_PLANNED' }]]);
  assert.deepEqual((await one.send('reopen-issue', { id: 'I_7' })).sent, [['reopenIssue', { issueId: 'I_7' }]]);
  assert.deepEqual((await one.send('close-issue', { id: 'I_7', reason: 'DUPLICATE', of: 5 })).sent, [['closeIssue', { issueId: 'I_7', stateReason: 'DUPLICATE', duplicateIssueId: 'I_5' }]]);
  // 元の Issue が無ければ、閉じない。知らない理由も
  for (const fields of [{ reason: 'DUPLICATE', of: 999 }, { reason: 'WHATEVER' }]) {
    const { code, sent } = await one.send('close-issue', { id: 'I_7', ...fields });
    assert.deepEqual([code, sent], [1, []]);
  }
});

test('貼り付けた画像は、文を送るときにだけ GitHub に送り、文の中の URL が替わる', async () => {
  const one = fresh();
  const bytes = Buffer.from(Array.from({ length: 3000 }, (_, i) => i % 256));
  const name = '1767000000000-abcdefgh';
  const text = bytes.toString('base64');
  for (const [at, part] of [text.slice(0, 2000), text.slice(2000)].entries()) assert.equal((await one.run('attach.pl', [name, 'image/png', at, part])).error, '');
  const kept = join(one.folder, 'data/attach', `${name}.png`);
  assert.deepEqual(readFileSync(kept), bytes);
  assert.deepEqual(writtenTo(one.gh), [], '貼り付けただけでは、送らない');
  const body = `見てください\n![画像](attached:${name})\n![画像](attached:${name})`;
  // 送れなければ、コメントも書かず、画像も残す
  one.change((state) => (state.refuseImage = true));
  const stopped = await one.send('comment', { id: 'PR_12', body });
  assert.match(stopped.error, /^画像を送信できませんでした。リポジトリへの書き込み権限が必要です/);
  assert.deepEqual([stopped.sent.map(([name]) => name.split(' ')[0]), existsSync(kept)], [['POST'], true]);
  one.change((state) => (state.refuseImage = false));
  const { sent } = await one.send('comment', { id: 'PR_12', body });
  const url = 'https://github.com/user-attachments/assets/00000000-0000-4000-8000-000000000001';
  assert.deepEqual(sent, [
    ['POST https://uploads.github.com/user-attachments/assets?name=image.png&content_type=image%2Fpng&repository_id=1234', null],
    ['addComment', { subjectId: 'PR_12', body: `見てください\n![画像](${url})\n![画像](${url})` }],
  ]);
  assert.equal(existsSync(kept), false, '送り終えたら、残さない');
  // 編集が、ほかの人の変更とぶつかった。何も送らず、画像も残るので、そのままもう一度保存できる
  await one.run('attach.pl', [name, 'image/png', 0, text]);
  one.change((state) => (state.sources.PR_12 = '新しい概要'));
  const edit = (was) => one.send('edit', { kind: 'pull', id: 'PR_12', body, was });
  const late = await edit('前の概要');
  assert.deepEqual([late.said, late.sent, existsSync(kept)], [{ now: '新しい概要' }, [], true]);
  assert.deepEqual([(await edit('新しい概要')).sent.map(([name]) => name.split(' ')[0]), existsSync(kept)], [['POST', 'updatePullRequest'], false]);
  // 行のコメントの中の画像も。もう無い画像は、送らずに知らせる
  const lost = await one.send('review', { id: 'PR_12', oid: 'x', event: 'COMMENT', body: '', threads: [{ path: 'a', side: 'RIGHT', line: 1, body: '![画像](attached:gone-gone)' }] });
  assert.deepEqual([lost.error, lost.sent], ['貼り付けた画像が見つかりません。もう一度貼り付けてください', []]);
});

test('置ける画像は、決めた種類と大きさだけ', async () => {
  const one = fresh();
  const odd = [['../../x', 'image/png', 0, ''], ['abcdefgh', 'image/svg+xml', 0, ''], ['abcdefgh', 'text/html', 0, ''], ['abcdefgh', 'image/png', '-1', '']];
  assert.deepEqual((await Promise.all(odd.map((words) => one.run('attach.pl', words)))).map(({ code }) => code), odd.map(() => 1));
  const piece = 'A'.repeat(400000);
  for (let at = 0; at < 40; at++) {
    const { code, error } = await one.run('attach.pl', ['bigbigbig', 'image/png', at, piece]);
    if (!code) continue;
    assert.equal(error, '画像は 10 MB までです');
    return assert.deepEqual(readdirSync(join(one.folder, 'data/attach')), []);
  }
  assert.fail('上限で止まらない');
});

test('Issue から始めると、新しいブランチの worktree とエージェントを頼み、つながりを覚える', async () => {
  const one = fresh();
  const link = { view: 'issue', host: 'github.com', repo: REPO, number: 7, title: '題' };
  const { said } = await one.load(0, 'tasks', 'github.com', REPO);
  assert.deepEqual(said, { projects: [{ id: 1, name: 'web-app' }], tasks: [{ id: 1, title: 'login', project: 1, branch: null, away: false, links: [], tabs: [] }], agents: [{ id: 'claude', name: 'Claude Code', prompt: true, chat: false }] });
  await one.run('start.pl', [JSON.stringify({ project: 1, title: '--題', link, branch: 'issue-7', agent: 'claude', prompt: '指示\n> 本文' })]);
  assert.deepEqual(one.told().filter(([noun, verb]) => noun === 'task' && verb !== 'list'), [['task', 'add', '--project', '1', '--branch', 'issue-7', '--agent', 'claude', '--prompt', '指示\n> 本文', '--', '--題'], ['task', 'open', '5']]);
  assert.deepEqual(JSON.parse(readFileSync(join(one.folder, 'data/links.json'), 'utf8')), { 5: [link] });
  assert.deepEqual(writtenTo(one.gh), []);
  // もうあるタスクは、開くだけ
  await one.run('start.pl', [JSON.stringify({ task: 3 })]);
  assert.deepEqual(one.told().at(-1), ['task', 'open', '3']);
});

test('エージェントに送るのは、動いているタブか、新しく始めるもの。GitHub には何も書かない', async () => {
  const tabs = [
    { tab: '1.1', kind: 'terminal', command: 'claude', label: '仕事', status: 'working' },
    { tab: '1.2', kind: 'terminal', command: 'vim', status: null },
    { tab: '1.3', kind: 'chat', command: null, status: 'blocked' },
    { tab: '2.1', kind: 'terminal', command: 'gone', status: null },
  ];
  const plugin = { id: 'claude', name: 'Claude Code', enabled: true, agent: true, programs: ['claude'], commands: [{ id: 'pick', prompt: false }, { id: 'start', prompt: true }] };
  const plugins = [plugin, { ...plugin, id: 'off', programs: ['gone'], enabled: false }, { id: 'editor', name: 'エディター', enabled: true, programs: ['vim'], commands: [{ id: 'open', prompt: false }] }];
  const one = fresh({ answers: { 'tab list': tabs, 'chat list': [{ chat: 8, task: 1, tab: '1.3', agent: 'claude', title: '' }], 'plugin list': plugins, 'chat open': '8' } });
  const { said, here } = await one.load(0, 'tasks', 'github.com', REPO);
  // 指示を受け取れないもの（エディターなど）が動いているタブは、入らない
  assert.deepEqual(said.tasks[0].tabs, [{ tab: '1.1', name: 'Claude Code 仕事', status: 'working' }, { tab: '1.3', name: 'Claude Code', status: 'blocked' }]);
  assert.deepEqual([said.agents, here], [[{ id: 'claude', name: 'Claude Code', prompt: true, chat: true }], { task: 1, branch: 'fix/login', links: [] }]);
  const give = async (ask) => {
    const before = one.told().length;
    const { code } = await one.run('give.pl', [JSON.stringify(ask)]);
    return [code, ...one.told().slice(before).filter(([, verb]) => verb !== 'list')];
  };
  const text = '--直して\n\n> 本文';
  assert.deepEqual(await give({ tab: '1.1', text }), [0, ['tab', 'prompt', '1.1', '--', text]]);
  // 「-」で始まると、エージェントの本体が、自分への指定として読む
  assert.deepEqual(await give({ task: 1, agent: 'claude', text }), [0, ['claude', 'start', ` ${text}`]]);
  assert.deepEqual(await give({ task: 1, agent: 'claude', chat: true, text }), [0, ['chat', 'open', '--task', '1', '--agent', 'claude', '--text', text], ['tab', 'focus', '1.3']]);
  // 有効でないものと、指示を受け取れないもの
  for (const agent of ['off', 'editor', 'none']) assert.deepEqual(await give({ task: 1, agent, text }), [1], agent);
  assert.deepEqual(writtenTo(one.gh), []);
});

test('送る文は、いくつものコメントの元の文を、まとめて読む', async () => {
  const one = fresh();
  one.change((state) => (state.sources.PR_12 = '<!-- 見えない -->\n本文'));
  const [first] = gitHub(one.gh).pulls[0].reviewThreads.nodes[0].comments.nodes;
  const { said } = await one.load(0, 'bodies', 'github.com', 'PR_12', 'gone', first.id);
  assert.deepEqual(said, [{ id: 'PR_12', author: { login: 'example-aoi' }, body: '<!-- 見えない -->\n本文' }, { id: first.id, author: { login: 'example-haru' }, body: said[1].body }]);
  assert.equal(askedOf(one.gh).length, 1);
});

/** PR から始める。fix/11 は同じリポジトリの、#20 はフォークからのもので、どちらも初めは 1 つ目のコミットまで */
const starting = () => {
  const one = fresh();
  const { git, bare } = one.work;
  const push = (...what) => git('push', '-q', '-f', bare, ...what);
  git('switch', '-q', 'main');
  push('fix/login~1:refs/heads/fix/11', 'fix/login~1:refs/pull/20/head');
  const start = async (pull) => {
    const { error, out } = await one.run('start.pl', [JSON.stringify({ project: 1, title: 'x', pull: { base: 'main', fork: false, ...pull }, agent: '' })]);
    assert.equal(error, '');
    const [flag, branch] = one.told().findLast(([, verb]) => verb === 'add').slice(4, 6);
    assert.equal(flag, '--checkout');
    return [branch, ...out.trim().split('\n').slice(1)];
  };
  const at = (name) => git('log', '-1', '--format=%s', name);
  return { one, git, push, start, at };
};

test('同じリポジトリの PR から始めると、手元に無いブランチは送り先の付いたものになり、あれば新しいコミットまで進む', async () => {
  const { one, git, push, start, at } = starting();
  const pull = { number: 11, branch: 'fix/11' };
  // 手元に無い。アプリが、origin/fix/11 から作る（「fix/11」と頼むと、見つからないと断られる）
  assert.deepEqual([await start(pull), at('origin/fix/11')], [['origin/fix/11'], '戻り先を覚える']);
  // つながりには、手元での名前を覚える（そこにいる間は、サイドパネルに出す PR になる）
  await one.run('start.pl', [JSON.stringify({ project: 1, title: 'x', pull: { base: 'main', ...pull }, link: { view: 'pull', number: 11 } })]);
  assert.deepEqual(JSON.parse(readFileSync(join(one.folder, 'data/links.json'), 'utf8'))[5], [{ view: 'pull', number: 11, branch: 'fix/11' }]);
  // 前に取ったものがあり、その後に push された
  git('branch', '-q', '--track', 'fix/11', 'origin/fix/11');
  push('fix/login:refs/heads/fix/11');
  assert.deepEqual([await start(pull), at('fix/11')], [['fix/11'], '試験を足す']);
  // 手元にだけコミットがある
  git('switch', '-q', 'fix/11');
  git('commit', '-q', '--allow-empty', '-m', '手元だけ');
  git('switch', '-q', 'main');
  assert.deepEqual([await start(pull), at('fix/11')], [['fix/11'], '手元だけ']);
  // 両方が進んだ。手元のコミットは消さずに、知らせる
  push('fix/login~1:refs/heads/fix/11');
  git('branch', '-q', '-f', 'other', 'fix/login~1');
  git('switch', '-q', 'other');
  git('commit', '-q', '--allow-empty', '-m', '向こうだけ');
  push('other:refs/heads/fix/11');
  git('switch', '-q', 'main');
  assert.deepEqual([await start(pull), at('fix/11'), at('origin/fix/11')], [['fix/11', '手元のブランチ fix/11 に、GitHub に無いコミットがあります。GitHub の新しいコミットは取り込んでいません。'], '手元だけ', '向こうだけ']);
});

test('自分のフォークから出した PR は、自分のブランチで始め、そのまま送れる', async () => {
  const { git, push, start, at } = starting();
  git('remote', 'set-url', 'origin', 'git@github.com:example-aoi/web-app.git');
  git('remote', 'add', 'upstream', `git@github.com:${REPO}.git`);
  push('fix/login:refs/heads/fix/login');
  const pull = { number: 20, branch: 'fix/login', fork: true, home: 'Example-Aoi/web-app' };
  assert.deepEqual([await start(pull), at('fix/login')], [['fix/login'], '試験を足す']);
  git('branch', '-q', '-D', 'fix/login');
  assert.deepEqual(await start(pull), ['origin/fix/login']);
  // 同じ名前の、関係の無いブランチが手元にある
  git('switch', '-q', '--orphan', 'fix/login');
  git('commit', '-q', '--allow-empty', '-m', '別のもの');
  git('switch', '-q', 'main');
  assert.deepEqual([await start(pull), at('fix/login'), at('pull/20/fix/login')], [['pull/20/fix/login'], '別のもの', '戻り先を覚える']);
});

test('ほかの人のフォークからの PR は、番号で取り、名前がぶつかっても混ざらない', async () => {
  const { one, git, push, start, at } = starting();
  const { bare } = one.work;
  // フォークの main からの PR
  const pull = { number: 20, branch: 'main', fork: true, home: 'example-stranger/web-app' };
  assert.deepEqual(await start(pull), ['pull/20/main']);
  assert.equal(git('config', 'branch.pull/20/main.merge'), 'refs/pull/20/head');
  assert.deepEqual([at('main'), at('pull/20/main')], ['はじめ', '戻り先を覚える'], '手元の main は、動かない');
  // もう一度始めると、新しいコミットまで進む
  push('fix/login:refs/pull/20/head');
  assert.deepEqual([await start(pull), at('pull/20/main')], [['pull/20/main'], '試験を足す']);
  assert.equal(git('for-each-ref', 'refs/github'), '');
  for (const branch of ['--upload-pack=x', 'a b', 'a..b:c']) assert.equal((await one.run('start.pl', [JSON.stringify({ project: 1, title: 'x', pull: { number: 20, branch, base: 'main', fork: true } })])).code, 1, branch);
  assert.equal(execFileSync('git', ['-C', bare, 'for-each-ref', '--format=%(refname)', 'refs/heads/main'], { encoding: 'utf8' }).trim(), 'refs/heads/main');
  assert.deepEqual(askedOf(one.gh), []);
});

test('タスクに PR と Issue をつなぎ、外し、番号から、仕事をしているタスクを探す', async () => {
  const folder = (one) => one.work.folder;
  const one = fresh({ answers: { 'tab list': [{ tab: '2.1', status: 'working' }, { tab: '2.2', status: null }] } });
  // 2 は自分の worktree を持つタスク、3 は何もつながっていないタスク
  one.answer({ 'task list': [{ id: 1, project: 1, title: 'login', folder: null }, { id: 2, project: 1, title: '戻り先', folder: folder(one) }, { id: 3, project: 1, title: 'x', folder: null }] });
  const link = async (task, ...words) => {
    const { code, out, error } = await one.run('link.pl', words, { more: { TASK_ID: task } });
    return code ? error : out.trimEnd().split('\n').filter(Boolean).map((row) => row.split('\t'));
  };
  const issue = ['issue', REPO, '7', 'ログインすると、いつもトップページに戻る'];
  const pull = ['pull', REPO, '12', 'ログインの後に、開いていたページへ戻す'];
  assert.deepEqual([await link('1', '#7'), await link('1', `https://github.com/${REPO}/pull/12/files`), await link('1')], [[issue], [pull], [pull, issue]]);
  // 同じものは、1 つだけ
  await link('1', '7');
  assert.equal((await link('1')).length, 2);
  // Issue は消え、PR は「外した」と覚える。サイドパネルは、それを見て出さない
  assert.deepEqual([await link('1', '7', '--remove'), await link('1', '12', '--remove'), await link('1')], [[issue], [pull], []]);
  const { here } = await one.load(0, 'side');
  assert.deepEqual(here.links.map(({ number, off }) => [number, off]), [[12, true]]);
  // つないだ PR は、つないだブランチにいる間だけ、番号でも聞く
  await link('1', '11');
  const asked = async () => (await one.load(0, 'side'), askedOf(one.gh).at(-1).variables);
  assert.deepEqual([(await asked()).pull, (one.work.git('switch', '-q', 'main'), await asked()).known], [11, false]);
  one.work.git('switch', '-q', 'fix/login');
  // 番号から探す。1 は外してあり、2 はブランチが同じ
  assert.deepEqual([await link('', '12', '--tasks'), await link('', '11', '--tasks')], [[['2', '戻り先', folder(one), '2.1']], [['1', 'login']]]);
  // 今の様子。見られないものは null
  const { said } = await one.load(0, 'linked', 'github.com', `${REPO}#7`, `${REPO}#999`, 'other/repo#1');
  assert.deepEqual([said[`${REPO}#7`].state, said[`${REPO}#999`], said['other/repo#1']], ['OPEN', null, null]);
  assert.deepEqual([await link('', '7'), await link('1', 'x'), await link('1', '7', '--gone')], ['タスクを開いてから実行してください', ...Array(2).fill('使い方: link [番号 | URL] [--remove | --tasks]')]);
  assert.deepEqual(writtenTo(one.gh), []);
});

test('知らないホストの URL を渡されても、gh を呼ばない', async () => {
  const one = fresh();
  for (const [script, ...words] of [['open.pl', 'https://evil.example.com/a/b/pull/1'], ['link.pl', 'https://evil.example.com/a/b/pull/1'], ['write.pl', JSON.stringify({ act: 'comment', host: 'evil.example.com', id: 'PR_1', body: 'x' })]]) {
    assert.match((await one.run(script, words)).error, /evil\.example\.com/, script);
  }
  assert.match((await one.load(0, 'compose', 'evil.example.com', 'a/b')).problem.text, /evil\.example\.com/);
  assert.deepEqual(askedOf(one.gh).filter(({ args }) => args[0] === 'api'), []);
});

test('PR の題と説明を書いてもらい、下書きとして置く。鍵のありそうなファイルは渡さない', async () => {
  const one = fresh({ answers: { 'text write': '\n**戻り先を覚える**\n\n## 概要\n戻ります。\n' } });
  const { folder, git } = one.work;
  for (const [name, text] of [['.env', 'SECRET=1'], ['pnpm-lock.yaml', 'lock-text'], ['b.txt', `${'あ'.repeat(20000)}`]]) writeFileSync(join(folder, name), text);
  git('add', '-f', '.');
  git('commit', '-q', '-m', '大きいもの');
  writeFileSync(join(one.folder, 'data/links.json'), JSON.stringify({ 1: [{ view: 'issue', host: 'github.com', repo: REPO, number: 7, title: '戻る' }] }));
  const kept = () => JSON.parse(readdirSync(join(one.folder, 'data/kept')).filter((name) => name.startsWith('handed-')).map((name) => readFileSync(join(one.folder, 'data/kept', name), 'utf8'))[0] ?? 'null');
  assert.equal((await one.run('words.pl', ['main', '## 概要'])).error, '');
  // マージ先などは入れない。使ったときに、利用者が選んだものを、元に戻さないように
  const { at, ...draft } = kept();
  assert.deepEqual([typeof at, draft], ['number', { title: '戻り先を覚える', body: '## 概要\n戻ります。' }]);
  const [, , how, flag, task, material] = one.told().find(([noun]) => noun === 'text');
  assert.deepEqual([flag, task], ['--task', '1']);
  assert.match(how, /write in Japanese/);
  assert.match(material, /^<branch>\nfix\/login -> main\n<\/branch>\n<commits>\n戻り先を覚える\n[^]*<issues>\n#7 戻る\n[^]*<template>\n## 概要\n[^]*<files>\n[^]*\.env[^]*<diff>\n[^]*\n\(cut\)\n<\/diff>\n$/);
  assert.ok(!/SECRET|lock-text|\ufffd/.test(material) && Buffer.byteLength(material) < 60000);
  // 題だけなら、もう 1 回だけ頼み、だめなら断る。書いてもらえない理由は、そのまま出す
  one.answer({ 'text write': '題だけ' });
  assert.equal((await one.run('words.pl', ['main'])).error, '説明を書いてもらえませんでした。もう一度お試しください');
  assert.equal(one.told().filter(([noun]) => noun === 'text').length, 3);
  one.answer({ 'text write': { refused: '文を書けるプラグインが有効になっていません' } });
  assert.equal((await one.run('words.pl', ['main'])).error, '文を書けるプラグインが有効になっていません');
  assert.equal(kept().title, '戻り先を覚える');
  // 題の頭の印は外す。中の記号は、そのまま
  one.answer({ 'text write': '# Title: `a` と #12 を直す \n\n本文' });
  await one.run('words.pl', ['main']);
  assert.equal(kept().title, '`a` と #12 を直す');
  // どこに送るか。設定で選んであれば、それだけ
  assert.deepEqual((await one.load(0, 'writers')).said, []);
  one.answer({ 'plugin list': ['a', 'b', 'c'].map((id) => ({ id, name: id.toUpperCase(), enabled: id !== 'b', writes: true })) });
  assert.deepEqual((await one.load(0, 'writers')).said, ['A', 'C']);
  one.answer({ 'config list': [{ key: 'changes.writer', value: 'c' }] });
  assert.deepEqual((await one.load(0, 'writers')).said, ['C']);
  assert.deepEqual(writtenTo(one.gh), []);
});

test('探す画面で打った言葉から、PR と Issue を見つける。続きを打ったら、前のものは聞かない', async () => {
  const one = fresh();
  const find = async (...words) => (await one.run('search.pl', words)).out.split('\n').filter(Boolean).map((line) => line.split('\t'));
  const row = (number, title, kind, view, more = {}) => [`#${number} ${title}`, `${REPO}・${kind}・オープン`, 'open', JSON.stringify({ host: 'github.com', number, repo: REPO, ...more, view })];
  assert.deepEqual(await find('#7'), [row(7, 'ログインすると、いつもトップページに戻る', 'Issue', 'issue')]);
  assert.deepEqual(await find(`https://github.com/${REPO}/pull/12/files`, 'start'), [row(12, 'ログインの後に、開いていたページへ戻す', 'PR', 'pull', { start: true })]);
  assert.deepEqual((await find('ログイン')).map(([title, detail]) => [title.slice(0, 10), detail]), [['#12 ログインの後', `${REPO}・PR・オープン`], ['#7 ログインすると', `${REPO}・Issue・オープン`]]);
  const { variables } = askedOf(one.gh).at(-1);
  assert.equal(variables.words, `(repo:${REPO}) ログイン in:title archived:false sort:updated-desc`);
  // 検索の条件としては読ませない。短い言葉、無い番号、つながらないときは、何も出さない
  await find('repo:other/x "a');
  assert.match(askedOf(one.gh).at(-1).variables.words, /^\(repo:example\/web-app\) "repo:other\/x" a in:title/);
  // 日本語は、2 文字から
  assert.equal((await find('戻す')).length, 1);
  const before = askedOf(one.gh).length;
  assert.deepEqual([await find('ab'), await find('字'), await find(' '), await find('https://evil.example.com/a/b/pull/1')], [[], [], [], []]);
  assert.equal(askedOf(one.gh).filter(({ args }) => args[0] === 'api').length, before);
  assert.deepEqual(await find('999'), []);
  one.change((state) => (state.offline = true));
  assert.deepEqual(await one.run('search.pl', ['ログイン']), { code: 0, out: '', error: '' });
  one.change((state) => (state.offline = false));
  // 聞く前に、続きを打った
  const [turn, count] = [join(one.folder, 'data/search-turn'), askedOf(one.gh).length];
  const early = find('ログ');
  while (!readFileSync(turn, 'utf8').endsWith(' ログ')) await new Promise((done) => setTimeout(done, 10));
  writeFileSync(turn, '1 ログイ');
  assert.deepEqual([await early, askedOf(one.gh).length], [[], count]);
  // 一部だけ取れなかった返事でも、取れた分を出す。題の制御文字は出さない
  one.change((state) => {
    state.partly = true;
    state.issues[0].title = 'ログイン\u001b[31m\u202e\tの後';
  });
  assert.deepEqual((await find('ログイン')).map(([title]) => title).at(-1), '#7 ログイン [31m の後');
  assert.deepEqual(writtenTo(one.gh), []);
});

test('探す言葉は、今いるリポジトリのホストにだけ送る。新しいタスクを始めるときは、今いるリポジトリだけ', async () => {
  const one = fresh();
  one.change((state) => (state.hosts = { 'git.example.com': [] }));
  const projects = ['web-app', 'docs', 'secret'].map((name, i) => ({ id: i + 1, name, path: i ? join(one.folder, name) : one.work.folder }));
  for (const [i, url] of [[1, 'git@github.com:example/docs.git'], [2, 'git@git.example.com:corp/secret.git']]) repository(projects[i].path).git('remote', 'set-url', 'origin', url);
  one.answer({ 'project list': projects });
  const words = async (...some) => (await one.run('search.pl', some), askedOf(one.gh).filter(({ args }) => args[0] === 'api').at(-1).variables.words.split(' in:title')[0]);
  assert.deepEqual([await words('社外秘の件'), await words('社外秘の件', 'start')], [`(repo:${REPO} OR repo:example/docs) 社外秘の件`, `(repo:${REPO}) 社外秘の件`]);
  assert.ok(askedOf(one.gh).every(({ args }) => !args.includes('git.example.com')));
});

test('タスクのカードに、PR の状態とチェックの結果を出す。1 回でまとめて聞き、聞けなければ前のものを出す', async () => {
  const one = fresh({ answers: { 'config list': [{ key: 'plugins.github.config_dir', value: '~/gh-work' }] } });
  const { git, folder } = one.work;
  // 2 は fix/login の worktree、3 は PR の無いブランチ、4 はつないだだけ、5 は main、6 は片付けたもの、7 は消えたフォルダ
  const trees = Object.fromEntries([[2, 'fix/login'], [3, 'none'], [5, 'main']].map(([task, branch]) => [task, join(one.folder, `tree${task}`)]));
  git('switch', '-q', '--detach');
  git('worktree', 'add', '-q', trees[2], 'fix/login');
  git('worktree', 'add', '-q', '-b', 'none', trees[3], 'main');
  git('worktree', 'add', '-q', trees[5], 'main');
  const task = (id, tree, more = {}) => ({ id, project: 1, title: 'x', folder: tree ?? null, place: '', ...more });
  one.answer({ 'task list': [task(1), task(2, trees[2]), task(3, trees[3]), task(4), task(5, trees[5]), task(6, trees[2], { place: 'archived' }), task(7, '/no/such/place')] });
  const link = (number, more = {}) => ({ view: 'pull', host: 'github.com', repo: REPO, number, title: '', ...more });
  const links = (all) => writeFileSync(join(one.folder, 'data/links.json'), JSON.stringify(all));
  links({ 4: [link(9), link(10), { ...link(7), view: 'issue' }] });
  one.change((state) => Object.assign(state.pulls.find(({ number }) => number === 9), { baseRefName: 'main', headRefName: 'main' }));
  const rows = async () => (await one.run('cards.pl', [], { cwd: folder })).out.split('\n').filter(Boolean).map((line) => line.split('\t'));
  const url = (number) => `https://github.com/${REPO}/pull/${number}`;
  assert.deepEqual(await rows(), [
    ['2', '#12 ✕', 'ログインの後に、開いていたページへ戻す・オープン・チェックが失敗・変更を依頼', 'error', url(12)],
    ['4', '#9 マージ済み', '依存を更新する・マージ済み', 'done', url(9)],
    ['4', '#10 下書き', '設定の画面に、とても長い題を付けたときに、折り返して最後まで読めるかを確かめるための PR・下書き', '', url(10)],
  ]);
  const asked = () => askedOf(one.gh).filter(({ args }) => args[0] === 'api');
  assert.equal(asked().length, 1);
  // 外した PR は、ブランチから見つかっても出さない
  links({ 2: [link(12, { off: true })] });
  assert.deepEqual(await rows(), []);
  // つないだものと、今のブランチの開いているもの。同じものは 1 つ。終わったものは、つないだものだけ
  links({ 2: [link(11), link(12)] });
  assert.deepEqual((await rows()).map(([, text]) => text.split(' ')[0]), ['#12', '#11']);
  one.change((state) => (state.pulls[0].state = 'MERGED'));
  links({ 2: [link(11)] });
  assert.deepEqual((await rows()).map(([, text]) => text.split(' ')[0]), ['#11']);
  one.change((state) => (state.pulls[0].state = 'OPEN'));
  links({});
  one.change((state) => (Object.assign(state.pulls[0], { reviewDecision: null }).statusCheckRollup.state = 'PENDING'));
  const [now] = await rows();
  assert.deepEqual([now[1], now[3]], ['#12 ●', 'warning']);
  // 1 つのホストにつながらなくても、ほかは新しくする
  writeFileSync(join(one.folder, 'data/cards.json'), JSON.stringify({ '~/gh-work\ngit.example.com': ['9\t#1\t前のもの\t\t'] }));
  links({ 4: [link(1, { host: 'git.example.com' })] });
  one.change((state) => Object.assign(state, { hosts: { 'git.example.com': [] }, away: 'git.example.com' }).pulls[0].statusCheckRollup.state = 'SUCCESS');
  const some = await rows();
  assert.deepEqual(some.map(([task, text]) => [task, text]), [['9', '#1'], ['2', '#12 ✓']]);
  // どこにもつながらない
  one.change((state) => (state.offline = true));
  assert.deepEqual(await rows(), some);
  assert.deepEqual(writtenTo(one.gh), []);
});

test('一覧の見方は、プロジェクトごとに覚える', async () => {
  const one = fresh({ answers: { 'task list': [{ id: 1, project: 1 }, { id: 2, project: 2 }] } });
  const keep = (task, ...words) => one.run('keep.pl', ['project:list', ...words], { more: { TASK_ID: String(task) } });
  await keep(1, '{"kind":"issues"}');
  assert.deepEqual([(await keep(1)).out, (await keep(2)).out], ['{"kind":"issues"}', '']);
});
});
