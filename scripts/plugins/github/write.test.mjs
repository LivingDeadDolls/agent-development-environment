// GitHub に書き込むもの（write.pl）と、レビューとマージの画面で読むもの。偽の gh で動かし、外には何も届かない
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { after, describe, test } from 'node:test';
import { askedOf, gitHub, writtenTo } from './gh.mjs';
import { REPO } from './github.mjs';
import { world } from './world.mjs';

const worlds = [];
const fresh = (options) => {
  const one = world(options);
  worlds.push(one);
  /** 書き込みを頼み、届いたものだけを返す */
  one.send = async (act, fields) => {
    const before = writtenTo(one.gh).length;
    const { code, out, error } = await one.write({ act, host: 'github.com', ...fields });
    return { code, error, said: code ? null : JSON.parse(out), sent: writtenTo(one.gh).slice(before) };
  };
  return one;
};
after(() => worlds.forEach((one) => one.dispose()));
const HEAD = '12'.padStart(40, 'b');

describe('書き込み', { concurrency: 4 }, () => {
test('会話: 書く・返信・解決・反応・直す・消す。頼んだものだけが 1 回届く', async () => {
  const one = fresh();
  const id = { of: (author) => gitHub(one.gh).pulls[0].timelineItems.nodes.find((node) => node.__typename === 'IssueComment' && node.author.login === author).id };
  const [thread] = gitHub(one.gh).pulls[0].reviewThreads.nodes;
  const cases = [
    ['comment', { id: 'PR_12', body: 'a "b" `c`\nd' }, ['addComment', { subjectId: 'PR_12', body: 'a "b" `c`\nd' }]],
    ['reply', { thread: thread.id, body: '直しました' }, ['addPullRequestReviewThreadReply', { pullRequestReviewThreadId: thread.id, body: '直しました' }]],
    ['resolve', { thread: thread.id, on: true }, ['resolveReviewThread', { threadId: thread.id }]],
    ['resolve', { thread: thread.id, on: false }, ['unresolveReviewThread', { threadId: thread.id }]],
    ['react', { id: 'PR_12', content: 'HEART', on: true }, ['addReaction', { subjectId: 'PR_12', content: 'HEART' }]],
    ['react', { id: 'PR_12', content: 'HEART', on: false }, ['removeReaction', { subjectId: 'PR_12', content: 'HEART' }]],
    ['edit', { kind: 'comment', id: id.of('example-aoi'), body: '新しい文' }, ['updateIssueComment', { id: id.of('example-aoi'), body: '新しい文' }]],
    ['edit', { kind: 'line', id: thread.comments.nodes[1].id, body: 'x' }, ['updatePullRequestReviewComment', { pullRequestReviewCommentId: thread.comments.nodes[1].id, body: 'x' }]],
    ['edit', { kind: 'pull', id: 'PR_12', title: '新しい題' }, ['updatePullRequest', { pullRequestId: 'PR_12', title: '新しい題' }]],
    ['edit', { kind: 'pull', id: 'PR_12', body: '' }, ['updatePullRequest', { pullRequestId: 'PR_12', body: '' }]],
    ['edit', { kind: 'issue', id: 'I_7', body: 'x' }, ['updateIssue', { id: 'I_7', body: 'x' }]],
    ['delete', { kind: 'line', id: thread.comments.nodes[1].id }, ['deletePullRequestReviewComment', { id: thread.comments.nodes[1].id }]],
    ['delete', { kind: 'comment', id: id.of('example-aoi') }, ['deleteIssueComment', { id: id.of('example-aoi') }]],
  ];
  for (const [act, fields, wanted] of cases) {
    const { error, sent } = await one.send(act, fields);
    assert.deepEqual([error, sent], ['', [wanted]], act);
  }
  // 直している間に、ほかの人が変えていたら、書かずに、今の文を返す。見せた後なら、書ける
  one.change((state) => (state.sources.PR_12 = '新しい概要'));
  const late = await one.send('edit', { kind: 'pull', id: 'PR_12', body: '私の概要', was: '前の概要' });
  assert.deepEqual([late.said, late.sent], [{ now: '新しい概要' }, []]);
  assert.equal((await one.send('edit', { kind: 'pull', id: 'PR_12', body: '私の概要', was: '新しい概要' })).sent.length, 1);
  assert.deepEqual((await one.send('edit', { kind: 'pull', id: 'PR_12', title: '題', was: '違う題' })).said, { now: '新しい題' });
  // 知らない頼みは、何も送らない
  const gone = await Promise.all([['edit', { kind: 'gone', id: 'x' }], ['delete', { kind: 'pull', id: 'PR_12' }], ['gone', {}]].map(([act, fields]) => one.send(act, fields)));
  for (const { code, sent } of gone) assert.deepEqual([code, sent], [1, []]);
});

test('レビュー: ためた行のコメントを、見せていたコミットに付けて、1 回で送る', async () => {
  const one = fresh();
  const threads = [
    { id: '1', path: 'src/login.ts', side: 'RIGHT', line: 12, start: null, body: '1 行' },
    { id: '2', path: 'src/login.ts', side: 'LEFT', line: 11, start: 9, body: '何行か' },
  ];
  const { sent } = await one.send('review', { id: 'PR_12', oid: HEAD, event: 'REQUEST_CHANGES', body: '理由', threads });
  assert.deepEqual(sent, [
    [
      'addPullRequestReview',
      {
        pullRequestId: 'PR_12',
        commitOID: HEAD,
        event: 'REQUEST_CHANGES',
        body: '理由',
        threads: [
          { path: 'src/login.ts', body: '1 行', line: 12, side: 'RIGHT' },
          { path: 'src/login.ts', body: '何行か', line: 11, side: 'LEFT', startLine: 9, startSide: 'LEFT' },
        ],
      },
    ],
  ]);
  // 見ていないコミットは、承認も差し戻しもしない。コメントは、見ていたコミットに付くので送れる
  for (const event of ['APPROVE', 'REQUEST_CHANGES']) {
    const { error, sent } = await one.send('review', { id: 'PR_12', oid: 'old', event, body: 'x', threads: [] });
    assert.match(error, /新しいコミット/);
    assert.deepEqual(sent, [], event);
  }
  assert.deepEqual((await one.send('review', { id: 'PR_12', oid: 'old', event: 'COMMENT', body: 'x', threads: [] })).sent, [['addPullRequestReview', { pullRequestId: 'PR_12', commitOID: 'old', event: 'COMMENT', body: 'x', threads: [] }]]);
  assert.deepEqual((await one.send('review', { id: 'PR_12', oid: HEAD, event: 'DISMISS', threads: [] })).sent, []);
});

test('レビュー: ファイル全体へのコメントは、書きかけに足してから出し、途中で止まったら、書きかけを残さない', async () => {
  const one = fresh();
  const review = { id: 'PR_12', oid: HEAD, event: 'COMMENT', body: '', threads: [{ path: 'docs/login.png', side: 'RIGHT', line: null, start: null, body: '画像を小さく' }] };
  const names = ({ sent }) => sent.map(([name]) => name);
  const done = await one.send('review', review);
  assert.deepEqual(names(done), ['addPullRequestReview', 'addPullRequestReviewThread', 'submitPullRequestReview']);
  assert.equal(done.sent[0][1].event, undefined, '書きかけとして作る');
  assert.deepEqual(done.sent[1][1], { pullRequestReviewId: done.sent[2][1].pullRequestReviewId, path: 'docs/login.png', body: '画像を小さく', subjectType: 'FILE' });
  one.change((state) => (state.refuse = 'Could not submit'));
  const stopped = await one.send('review', review);
  assert.match(stopped.error, /Could not submit/);
  assert.equal(names(stopped).at(-1), 'deletePullRequestReview');
});

test('マージ: 見せたコミットと、選んだ方法と、直した文で送る。先に進んでいたら、GitHub が断る', async () => {
  const one = fresh();
  const same = { pullRequestId: 'PR_12', expectedHeadOid: HEAD };
  const ask = { id: 'PR_12', oid: HEAD, method: 'SQUASH', title: '題', body: '' };
  const drop = { ref: 'REF_12', branch: 'fix/login', 'head-repo': REPO };
  const stopped = await one.send('merge', { ...ask, how: 'now', oid: 'old', ...drop });
  assert.match(stopped.error, /Head branch was modified/);
  assert.deepEqual(stopped.sent.map(([name]) => name), ['mergePullRequest'], 'マージできなければ、ブランチも消さない');
  for (const [how, fields, wanted] of [
    ['auto', {}, ['enablePullRequestAutoMerge', { ...same, mergeMethod: 'SQUASH', commitHeadline: '題', commitBody: '' }]],
    ['auto-off', {}, ['disablePullRequestAutoMerge', { pullRequestId: 'PR_12' }]],
    ['queue', {}, ['enqueuePullRequest', same]],
    ['unqueue', {}, ['dequeuePullRequest', { id: 'PR_12' }]],
    ['now', { method: 'REBASE', title: undefined, body: undefined }, ['mergePullRequest', { ...same, mergeMethod: 'REBASE' }]],
  ]) assert.deepEqual((await one.send('merge', { ...ask, how, ...fields })).sent, [wanted], how);
  for (const { code, sent } of await Promise.all([{ how: 'now', method: 'FORCE' }, { how: 'gone' }].map((fields) => one.send('merge', { ...ask, ...fields })))) assert.deepEqual([code, sent], [1, []]);
  // そのブランチをマージ先にしている PR があれば、消さない（消すと、GitHub がその PR を閉じる）。マージは済んでいるので、失敗にはしない
  one.change((state) => (state.pulls[1].baseRefName = 'fix/login'));
  const kept = await one.send('merge', { ...ask, how: 'now', ...drop });
  assert.deepEqual([kept.said, kept.sent.length], [{ left: 'ブランチ fix/login は、#11 のマージ先になっているため、削除しませんでした' }, 1]);
  one.change((state) => (state.pulls[1].baseRefName = 'main'));
  const both = await one.send('merge', { ...ask, how: 'now', ...drop });
  assert.deepEqual([both.said, both.sent.at(-1)], [{ left: null }, ['deleteRef', { refId: 'REF_12' }]]);
});

test('下書き・閉じる・開き直す・更新・取り消し・ブランチの削除・カードの移動', async () => {
  const one = fresh();
  for (const [act, fields, wanted] of [
    ['ready', { id: 'PR_10', on: true }, ['markPullRequestReadyForReview', { pullRequestId: 'PR_10' }]],
    ['ready', { id: 'PR_10', on: false }, ['convertPullRequestToDraft', { pullRequestId: 'PR_10' }]],
    ['close', { id: 'PR_10', on: true }, ['closePullRequest', { pullRequestId: 'PR_10' }]],
    ['close', { id: 'PR_10', on: false }, ['reopenPullRequest', { pullRequestId: 'PR_10' }]],
    ['update', { id: 'PR_12', oid: HEAD }, ['updatePullRequestBranch', { pullRequestId: 'PR_12', expectedHeadOid: HEAD, updateMethod: 'MERGE' }]],
    ['revert', { id: 'PR_9' }, ['revertPullRequest', { pullRequestId: 'PR_9' }]],
    ['delete-branch', { ref: 'REF_9', branch: 'fix/9', 'head-repo': REPO }, ['deleteRef', { refId: 'REF_9' }]],
    ['card', { project: 'PVT_1', id: 'PVTI_7', field: 'F_status', value: { singleSelectOptionId: 'O_done' } }, ['updateProjectV2ItemFieldValue', { projectId: 'PVT_1', itemId: 'PVTI_7', fieldId: 'F_status', value: { singleSelectOptionId: 'O_done' } }]],
    ['card', { project: 'PVT_1', id: 'PVTI_7', field: 'F_status', value: null }, ['clearProjectV2ItemFieldValue', { projectId: 'PVT_1', itemId: 'PVTI_7', fieldId: 'F_status' }]],
    ['viewed', { id: 'PR_12', path: 'a b.ts', on: true }, ['markFileAsViewed', { pullRequestId: 'PR_12', path: 'a b.ts' }]],
  ]) assert.deepEqual((await one.send(act, fields)).sent, [wanted], act);
});

test('送り終えた書きかけは、ページが閉じていても消え、送っていないものと、失敗したものは残る', async () => {
  const one = fresh();
  const keep = async (name, value) => (await one.run('keep.pl', value === undefined ? [name] : [name, JSON.stringify(value)])).out;
  await keep('comment-PR_12', '書きかけ');
  await keep('review-PR_12', [{ id: '1' }, { id: '2' }]);
  // 1 つずつ足す・替える・外す。同時に足しても、どちらも残る
  const row = (...rows) => one.run('keep.pl', ['edits-PR_12', '--rows', JSON.stringify(rows)]);
  await Promise.all([row(['a', { id: 'a', text: 'x' }]), row(['b', { id: 'b', text: 'z' }]), row(['c', { id: 'c' }])]);
  await row(['b', { id: 'b', text: 'y' }], ['c', null], ['gone', null]);
  assert.deepEqual(JSON.parse(await keep('edits-PR_12')).sort((p, q) => (p.id < q.id ? -1 : 1)), [{ id: 'a', text: 'x' }, { id: 'b', text: 'y' }]);
  await one.send('comment', { id: 'PR_404', body: 'x', forget: ['comment-PR_12'] });
  one.change((state) => (state.offline = true));
  await one.send('comment', { id: 'PR_12', body: 'x', forget: ['comment-PR_12'] });
  assert.equal(await keep('comment-PR_12'), '"書きかけ"');
  one.change((state) => (state.offline = false));
  await one.send('comment', { id: 'PR_12', body: 'x', forget: ['comment-PR_12'], sent: { 'review-PR_12': ['1'], 'edits-PR_12': ['a'] } });
  assert.deepEqual([await keep('comment-PR_12'), await keep('review-PR_12'), await keep('edits-PR_12')], ['', '[{"id":"2"}]', '[{"id":"b","text":"y"}]']);
  await one.send('comment', { id: 'PR_12', body: 'x', sent: { 'review-PR_12': ['2'] } });
  assert.equal(await keep('review-PR_12'), '');
  // 送り終えたものを消している間に足したものも、消えず、送ったものは戻らない
  const some = Array.from({ length: 6 }, (_, i) => `n${i}`);
  const add = (id) => one.run('keep.pl', ['review-PR_12', '--rows', JSON.stringify([[id, { id }]])]);
  await add('sent');
  await Promise.all([one.send('comment', { id: 'PR_12', body: 'x', sent: { 'review-PR_12': ['sent'] } }), ...some.map(add)]);
  assert.deepEqual(JSON.parse(await keep('review-PR_12')).map(({ id }) => id).sort(), some);
  // 名前で、ほかのファイルには触れない。書き込みは済んでいるので、失敗にはしない
  assert.equal((await one.send('comment', { id: 'PR_12', body: 'x', forget: ['../links'] })).code, 0);
});

test('CI のやり直しは、番号とリポジトリの形を確かめてから送る', async () => {
  const one = fresh();
  const paths = async (fields) => (await one.send('rerun', { repo: REPO, runs: [500, 501], ...fields })).sent.map(([name]) => name);
  assert.deepEqual(await paths({ how: 'failed' }), [500, 501].map((run) => `POST repos/${REPO}/actions/runs/${run}/rerun-failed-jobs`));
  assert.deepEqual(await paths({ how: 'all', runs: [500] }), [`POST repos/${REPO}/actions/runs/500/rerun`]);
  assert.deepEqual(await paths({ how: 'approve', runs: [500] }), [`POST repos/${REPO}/actions/runs/500/approve`]);
  assert.deepEqual(await Promise.all([{ how: 'delete' }, { how: 'all', runs: ['500/../../x'] }, { how: 'all', repo: 'example/web-app/../../x' }].map(paths)), [[], [], []]);
});

test('書いた後は、前の返事を見せない。書けなければ、理由を出す', async () => {
  const one = fresh();
  const title = async (most) => (await one.load(most, 'pull', 'github.com', REPO, 12)).said.data.repository.pullRequest.title;
  await title(0);
  one.change((state) => (state.pulls[0].title = '変わった題'));
  assert.notEqual(await title(600), '変わった題');
  await one.send('edit', { kind: 'pull', id: 'PR_12', body: 'x' });
  assert.equal(await title(600), '変わった題');
  assert.equal((await one.send('close', { id: 'PR_404', on: true })).error, '見つからないか、表示する権限がありません');
});
});

describe('レビューとマージの画面で読むもの', { concurrency: 4 }, () => {
test('差分・確認済みの印・ファイルの中身・元の文・マージの文・補う候補', async () => {
  const one = fresh();
  const files = (await one.load(0, 'files', 'github.com', REPO, 12, HEAD, 'main')).said;
  assert.deepEqual(files.flat().map(({ filename }) => filename), ['src/login.ts', 'src/safe.ts', 'test/login.test.ts', 'docs/login.png']);
  // GitHub が返すのは、いつも先端の差分。前のコミットのものとして、覚えない
  const old = await one.load(0, 'files', 'github.com', REPO, 12, 'a'.repeat(40), 'main');
  assert.deepEqual([old.problem.kind, old.said], ['moved-head', undefined]);
  assert.deepEqual((await one.load(0, 'viewed', 'github.com', REPO, 12)).said.map(({ viewerViewedState }) => viewerViewedState), ['UNVIEWED', 'DISMISSED', 'UNVIEWED', 'UNVIEWED']);
  assert.equal((await one.load(0, 'text', 'github.com', REPO, HEAD, '日本 語/a?b#c.ts')).said.lines[41], '42 行目');
  assert.ok(askedOf(one.gh).at(-1).args.includes(`repos/${REPO}/contents/%E6%97%A5%E6%9C%AC%20%E8%AA%9E/a%3Fb%23c.ts?ref=${HEAD}`));
  const [mine] = gitHub(one.gh).pulls[0].timelineItems.nodes.filter(({ __typename, author }) => __typename === 'IssueComment' && author.login === 'example-aoi');
  assert.equal((await one.load(0, 'source', 'github.com', mine.id)).said.data.node.body, '直しました。もう一度見てください。');
  assert.match((await one.load(0, 'merge', 'github.com', REPO, 12)).said.data.repository.pullRequest.squashBody, /Co-authored-by/);
  assert.deepEqual((await one.load(0, 'complete', 'github.com', REPO, '@', 'ha')).said.data.repository.mentionableUsers.nodes, [{ login: 'example-haru', name: 'haru' }]);
  assert.ok((await one.load(0, 'complete', 'github.com', REPO, '#', '')).said.data.issues.nodes.length > 3);
  // GitHub Projects。終わったものは出さない
  assert.deepEqual((await one.load(0, 'projects', 'github.com/example')).said, [{ host: 'github.com', owner: 'example', id: 'PVT_1', number: 3, title: 'リリースの計画', url: 'https://github.com/orgs/example/projects/3' }]);
  assert.equal((await one.load(0, 'project', 'github.com', 'PVT_1')).said.data.node.views.nodes.length, 3);
  assert.deepEqual((await one.load(0, 'cards', 'github.com', 'PVT_1', 'ログイン')).said.map(({ data }) => data.node.items.nodes.length), [2]);
  assert.deepEqual(writtenTo(one.gh), []);
});

test('競合するファイルは、手元の git で調べ、何も書き換えない', async () => {
  const one = fresh();
  const { work } = one;
  const [head, before] = [work.git('rev-parse', 'HEAD'), () => [work.git('status', '--porcelain'), work.git('rev-parse', 'HEAD'), work.git('for-each-ref')].join('\n')];
  assert.equal((await one.run('conflicts.pl', ['main', head])).out, '', '競合していない');
  // マージ先が、同じ行を先に書き換えた
  work.git('switch', '-q', 'main');
  writeFileSync(join(work.folder, '日本語.txt'), 'main\n');
  work.commit('main の変更');
  work.git('update-ref', 'refs/remotes/origin/main', 'HEAD');
  work.git('switch', '-q', 'fix/login');
  writeFileSync(join(work.folder, '日本語.txt'), 'login\n');
  work.commit('こちらの変更');
  const was = before();
  assert.deepEqual((await one.run('conflicts.pl', ['main', work.git('rev-parse', 'HEAD')])).out.trimEnd().split('\n').sort(), ['a.txt', '日本語.txt']);
  assert.equal(before(), was);
  // 手元に無いコミットや、細工した名前では、何も出さず、何も動かさない
  const odd = [['main', 'b'.repeat(40)], ['gone', head], ['main', '--help'], ['../../heads/main', head], []];
  assert.deepEqual((await Promise.all(odd.map((words) => one.run('conflicts.pl', words)))).map(({ out }) => out), odd.map(() => ''));
  assert.equal(execFileSync('git', ['-C', work.folder, 'stash', 'list'], { encoding: 'utf8' }), '');
});
});
