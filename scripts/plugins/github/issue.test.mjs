// Issue の作成と操作・ラベルなどの変更・画像・タスクを始めること。偽の gh と偽のアプリの CLI で動かし、外には何も届かない
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { after, describe, test } from 'node:test';
import { askedOf, writtenTo } from './gh.mjs';
import { REPO } from './github.mjs';
import { world } from './world.mjs';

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
  assert.deepEqual(said, { projects: [{ id: 1, name: 'web-app' }], tasks: [{ id: 1, title: 'login', project: 1, branch: null, away: false, links: [] }], agents: [{ id: 'claude', name: 'Claude Code' }] });
  await one.run('start.pl', [JSON.stringify({ project: 1, title: '--題', link, branch: 'issue-7', agent: 'claude', prompt: '指示\n> 本文' })]);
  assert.deepEqual(one.told().filter(([noun, verb]) => noun === 'task' && verb !== 'list'), [['task', 'add', '--project', '1', '--branch', 'issue-7', '--agent', 'claude', '--prompt', '指示\n> 本文', '--', '--題'], ['task', 'open', '5']]);
  assert.deepEqual(JSON.parse(readFileSync(join(one.folder, 'data/links.json'), 'utf8')), { 5: [link] });
  assert.deepEqual(writtenTo(one.gh), []);
  // もうあるタスクは、開くだけ
  await one.run('start.pl', [JSON.stringify({ task: 3 })]);
  assert.deepEqual(one.told().at(-1), ['task', 'open', '3']);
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
  const { git, push, start, at } = starting();
  const pull = { number: 11, branch: 'fix/11' };
  // 手元に無い。アプリが、origin/fix/11 から作る（「fix/11」と頼むと、見つからないと断られる）
  assert.deepEqual([await start(pull), at('origin/fix/11')], [['origin/fix/11'], '戻り先を覚える']);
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

test('一覧の見方は、プロジェクトごとに覚える', async () => {
  const one = fresh({ answers: { 'task list': [{ id: 1, project: 1 }, { id: 2, project: 2 }] } });
  const keep = (task, ...words) => one.run('keep.pl', ['project:list', ...words], { more: { TASK_ID: String(task) } });
  await keep(1, '{"kind":"issues"}');
  assert.deepEqual([(await keep(1)).out, (await keep(2)).out], ['{"kind":"issues"}', '']);
});
});
