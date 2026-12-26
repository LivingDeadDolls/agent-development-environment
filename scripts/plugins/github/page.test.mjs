// GitHub のプラグインのページの、判断だけの部分。画面に描いた様子は、通しの試験（scripts/e2e）で見る
import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { ago, clean, speak, t, took } from '../../../plugins/github/page/base.js';
import { wordsOf } from '../../../plugins/github/page/list.js';
import { linkOf, rebuild } from '../../../plugins/github/page/markup.js';
import { checksOf, countsOf, firstWords, goesOn, isView, mergeOf, paceOf, pullOf, reviewersOf, rollupOf, stateOf, stopOf, viewOf } from '../../../plugins/github/page/pull.js';
import { eventOf, joined, stepsOf } from '../../../plugins/github/page/talk.js';
import { answer, first, REPO } from './github.mjs';
import { plugin } from './world.mjs';

const texts = JSON.parse(readFileSync(join(plugin, 'texts.json'), 'utf8'));
speak(texts, 'ja');
const [login, , draft, merged] = first().pulls;
const only = (pull, ...nodes) => ({ ...pull, statusCheckRollup: { contexts: { nodes } } });
const checkRun = (name, conclusion, more = {}) => ({ __typename: 'CheckRun', id: name + more.startedAt, databaseId: 1, name, status: conclusion ? 'COMPLETED' : 'QUEUED', conclusion, startedAt: '2031-01-01T00:00:00Z', checkSuite: { app: { slug: 'github-actions', name: 'GitHub Actions' }, workflowRun: { databaseId: 5, event: 'push', workflow: { name: 'CI' } } }, ...more });

test('チェックは、落ちたもの・動いているものを先に出し、同じものは新しいほうだけにする', () => {
  assert.deepEqual(checksOf(login).map(({ name, state }) => [name, state]), [['test (ubuntu)', 'failed'], ['build', 'running'], ['deploy/preview', 'passed'], ['lint', 'passed'], ['test (macos)', 'passed'], ['types', 'passed'], ['e2e', 'skipped']]);
  assert.deepEqual(countsOf(login), { failed: 1, running: 1, passed: 4, skipped: 1 });
  const twice = only(login, checkRun('a', 'FAILURE'), checkRun('a', 'SUCCESS', { startedAt: '2031-01-01T00:01:00Z' }));
  assert.deepEqual(checksOf(twice).map(({ state }) => state), ['passed']);
  // 知らない結果は、見落とさないように、落ちたものとして出す
  assert.deepEqual([checkRun('a', 'BRAND_NEW'), checkRun('b', 'CANCELLED'), checkRun('c', null), checkRun('d', 'NEUTRAL')].map((one) => checksOf(only(login, one))[0]).map(({ state, word }) => `${state} ${word}`), ['failed failed', 'failed cancelled', 'running waiting', 'skipped skipped']);
  // 記録を読めるのは、GitHub Actions のものだけ
  assert.deepEqual([checksOf(login)[0].job, checksOf(login)[2].job], [9001, null]);
  assert.deepEqual([rollupOf(login), rollupOf(draft)], ['failed', null]);
  // 一覧では、数だけが届く
  const listed = answer(first(), { args: ['-'], query: 'search(', variables: { words: 'is:pr' } }).content.data.search.nodes;
  assert.deepEqual(countsOf(listed[0]), countsOf(login));
});

test('今いるブランチの PR は、同じ持ち主のもののうち、開いているもの', () => {
  const here = { from: 'example/web-app', head: 'fix/login', work: { oid: 'x', count: 2 } };
  const repository = (...nodes) => ({ defaultBranchRef: { name: 'main' }, pullRequests: { nodes } });
  const other = { ...login, number: 1, headRepositoryOwner: { login: 'stranger' } };
  assert.equal(pullOf(repository(other, merged, login), here).number, 12);
  assert.equal(pullOf(repository(other, merged), here).number, 9, '終わったものは、開いているものが無いときだけ');
  assert.equal(pullOf(repository(other), here), null, 'ほかの人の、同じ名前のブランチ');
  assert.equal(pullOf(repository(merged), { ...here, head: 'main' }), null, '昔、main から出したもの');
  assert.equal(pullOf({ ...repository(login), pullRequest: draft }, here).number, 10, 'gh pr checkout で取り出したもの');
  assert.equal(pullOf(null, here), null);
  assert.deepEqual([goesOn(merged, here), goesOn(login, here), goesOn(merged, { ...here, work: { oid: merged.headRefOid, count: 2 } })], [true, false, false]);
});

test('4 つのボタンは、今できることだけを押せる', () => {
  const repository = { defaultBranchRef: { name: 'main' } };
  const say = (act, more = {}, { pull = null, place = repository, ...where } = {}) => {
    const work = { base: 'main', oid: 'x', count: 2, unsent: 2, behind: 0, ...more, tree: { changed: 1, staged: 0, conflicted: 0, ...more.tree } };
    const word = stopOf(act, { from: 'example/web-app', repo: 'example/web-app', branch: 'fix/login', head: 'fix/login', ...where, work }, place, pull);
    assert.ok(word === null || `stop-${word}` in texts.ja, word);
    return word;
  };
  assert.deepEqual(['commit', 'push', 'pull'].map((act) => say(act)), [null, null, null]);
  assert.deepEqual([say('commit', { tree: { changed: 0 } }), say('commit', { tree: { conflicted: 1 } }), say('commit', {}, { branch: '' })], ['no-changes', 'conflicted', null]);
  assert.deepEqual([say('push', { unsent: 0 }), say('push', { behind: 1 }), say('push', {}, { branch: '' }), say('push', { unsent: null }), say('push', { unsent: null, count: 0 })], ['nothing-to-push', 'behind', 'no-branch', null, 'nothing-to-push']);
  // PR に無いコミットがあっても、開いている PR があれば、プッシュだけでよい
  assert.deepEqual([say('pull', {}, { pull: login }), say('pull', {}, { pull: merged }), say('pull', { oid: merged.headRefOid }, { pull: merged })], ['has-pull', null, 'no-new-commits']);
  assert.deepEqual([say('pull', { count: 0 }), say('pull', {}, { head: 'main' }), say('pull', {}, { head: 'main', from: 'example-aoi/web-app' }), say('pull', {}, { place: null }), say('pull', {}, { branch: '' })], ['no-commits', 'on-base', null, 'no-place', 'no-branch']);
  // GitHub につながらなくても、コミットとプッシュはできる
  assert.deepEqual(['commit', 'push'].map((act) => say(act, {}, { place: undefined })), [null, null]);
});

test('マージできない理由を、分かるものから言い当てる', () => {
  const say = (more) => mergeOf({ ...login, statusCheckRollup: null, reviewDecision: null, ...more })?.word;
  const words = [
    [{ mergeStateStatus: 'CLEAN' }, 'ready'],
    [{ mergeStateStatus: 'UNSTABLE', statusCheckRollup: only(login, checkRun('a', 'FAILURE')).statusCheckRollup }, 'ready-failed'],
    [{ mergeStateStatus: 'UNSTABLE', statusCheckRollup: only(login, checkRun('a', null)).statusCheckRollup }, 'ready-running'],
    [{ mergeStateStatus: 'DIRTY', isDraft: true }, 'conflict'],
    [{ mergeStateStatus: 'DRAFT', isDraft: true }, 'draft'],
    [{ mergeStateStatus: 'BEHIND' }, 'behind'],
    [{ mergeStateStatus: 'BLOCKED' }, 'blocked'],
    [{ mergeStateStatus: 'BLOCKED', reviewDecision: 'REVIEW_REQUIRED' }, 'review'],
    [{ mergeStateStatus: 'BLOCKED', reviewDecision: 'CHANGES_REQUESTED' }, 'changes'],
    [{ mergeStateStatus: 'BLOCKED', statusCheckRollup: login.statusCheckRollup }, 'failed'],
    [{ mergeStateStatus: 'BLOCKED', autoMergeRequest: {} }, 'auto'],
    [{ mergeStateStatus: 'CLEAN', isInMergeQueue: true }, 'queued'],
    [{ mergeStateStatus: 'UNKNOWN' }, 'unknown'],
    [{ state: 'MERGED' }, undefined],
  ];
  for (const [more, word] of words) assert.equal(say(more), word, JSON.stringify(more).slice(0, 80));
  assert.deepEqual([paceOf(login), paceOf(merged), paceOf({ ...login, statusCheckRollup: null }), paceOf(null)], [15, 300, 60, 60]);
});

test('ページのコードに、定義の無い名前が無い', async () => {
  // ページは、ビルドも型の検査もしない。画面の道具（TypeScript）を借りて、名前だけを見る
  const root = fileURLToPath(new URL('../../../', import.meta.url));
  const flags = '--allowJs --checkJs --noEmit --skipLibCheck --target es2023 --lib es2024,dom,dom.iterable --module esnext --moduleResolution bundler'.split(' ');
  const said = await new Promise((done) => execFile(process.execPath, [join(process.env.UI_MODULES ?? join(root, 'ui/node_modules'), 'typescript/bin/tsc'), ...flags, ...['main', 'side'].map((name) => join(plugin, `page/${name}.js`))], { cwd: root }, (_, out) => done(out)));
  const missing = said.split('\n').filter((line) => /error TS(2304|2305|2307|2552|2724|18004):/.test(line));
  // アプリが渡す plugin だけは、このコードの中に無い（これが挙がるのは、検査が中身を見ている証拠でもある）
  const known = missing.filter((line) => line.includes("Cannot find name 'plugin'"));
  assert.ok(known.length > 3, said.slice(0, 400));
  assert.deepEqual(missing.filter((line) => !known.includes(line)), []);
});

test('状態とレビューの言葉', () => {
  assert.deepEqual([login, draft, merged, { state: 'CLOSED' }, { __typename: 'Issue', state: 'CLOSED', stateReason: 'NOT_PLANNED' }, { __typename: 'Issue', state: 'CLOSED', stateReason: 'COMPLETED' }].map(stateOf), ['open', 'draft', 'merged', 'closed', 'dropped', 'done']);
  assert.deepEqual(reviewersOf(login), [{ name: 'example-haru', word: 'changes' }, { name: 'example-mio', word: 'approved' }, { name: 'web-team', word: 'asked' }]);
});

test('新しい PR の初めの題と本文', () => {
  const commits = [{ title: 'a', body: 'b' }, { title: 'c', body: '' }];
  assert.deepEqual(firstWords({ branch: 'fix/x', work: { commits: [commits[0]] } }), { title: 'a', body: 'b' });
  assert.deepEqual(firstWords({ branch: 'feat/open-the_menu', work: { commits } }), { title: 'Open the menu', body: '- a\n- c' });
  assert.equal(firstWords({ branch: 'x', work: { commits } }, '## 概要').body, '## 概要');
  assert.deepEqual(firstWords({ branch: 'x', work: {} }), { title: 'X', body: '' });
});

test('一覧の絞り込みは、GitHub の検索の言葉になる', () => {
  assert.equal(wordsOf({ kind: 'pulls', name: 'asked' }), 'is:pr is:open review-requested:@me sort:updated-desc archived:false');
  assert.equal(wordsOf({ kind: 'issues', name: 'open', filters: { people: 'nobody' }, sort: 'talked', typed: ' label:bug 戻る ' }), 'is:issue is:open no:assignee label:bug 戻る sort:comments-desc archived:false');
  // OR を使った言葉は、( ) で囲まないと、選んでいないリポジトリのものまで出る
  const typed = (words) => wordsOf({ kind: 'pulls', name: 'open', typed: words }).replace('is:pr is:open ', '').replace(' sort:updated-desc archived:false', '');
  assert.deepEqual(['hooks OR signals', '(a OR b) label:x', 'a) OR (is:closed', 'a" OR b', '"f(" x', 'f( x', 'android order'].map(typed), ['(hooks OR signals)', '((a OR b) label:x)', '(a OR is:closed)', '(a OR b)', '"f(" x', 'f x', 'android order']);
  // 前の版で覚えた、もう無いもの
  assert.equal(wordsOf({ kind: 'pulls', name: 'gone', filters: { gone: 'x' }, sort: 'gone' }), 'is:pr is:open sort:updated-desc archived:false');
});

test('タブの中で開けるのは、同じホストの PR と Issue だけ', () => {
  assert.deepEqual(viewOf(`https://github.com/${REPO}/pull/12`, 'github.com'), { view: 'pull', host: 'github.com', repo: REPO, number: 12, title: '#12' });
  assert.equal(viewOf(`https://github.com/${REPO}/issues/7#issuecomment-1`, 'github.com').view, 'issue');
  for (const url of [`https://github.com/${REPO}`, `https://github.com/${REPO}/pull/12/files`, `https://githubXcom/${REPO}/pull/1`, `https://evil.example.com/https://github.com/${REPO}/pull/12`]) assert.equal(viewOf(url, 'github.com'), null, url);
  assert.ok(isView({ view: 'pull', host: 'github.com', repo: REPO, number: 1 }));
  for (const kept of [null, 'x', { view: 'list' }, { view: 'pull', host: 'a b', repo: REPO, number: 1 }, { view: 'pull', host: 'github.com', repo: '../x/y', number: 1 }, { view: 'pull', host: 'github.com', repo: REPO, number: '1' }]) assert.ok(!isView(kept), JSON.stringify(kept));
});

/** 動かない文書の代わり。[要素, 属性, ...中身] */
const parse = (one) => {
  if (typeof one === 'string') return { nodeType: 3, data: one, textContent: one };
  const [tag, props, ...inside] = one;
  const childNodes = inside.map(parse);
  return { nodeType: 1, localName: tag, childNodes, textContent: childNodes.map(({ textContent }) => textContent).join(''), getAttribute: (name) => props[name] ?? null, hasAttribute: (name) => name in props };
};
const opened = [];
/** 作り直したもの。[要素か部品の名前, 属性, 中身…] */
const built = (one, more = {}) => rebuild(parse(one), { base: 'https://github.com/', onLink: (url) => opened.push(url), make: (tag, props, inside) => [typeof tag === 'string' ? tag : tag.name, props, ...(inside ?? [])], ...more });

test('本文は、許した要素と属性だけを作り直す', () => {
  const plain = (one) => JSON.stringify(built(one));
  assert.equal(plain(['p', { dir: 'auto', style: 'position: fixed', onclick: 'x()', id: 'menu' }, 'a', ['script', {}, 'x()'], ['b', {}, 'c']]), '["p",{},"a",null,["b",{},"c"]]');
  for (const tag of ['script', 'style', 'iframe', 'object', 'embed', 'form', 'button', 'textarea', 'select', 'svg', 'math', 'template', 'link', 'meta', 'base', 'title', 'audio', 'dialog']) assert.equal(built([tag, {}, '中身']), null, tag);
  // 知らない要素は、中身だけを残す
  assert.equal(plain(['blink', { onclick: 'x()' }, 'a', ['em', {}, 'b']]), '["a",["em",{},"b"]]');
  assert.equal(plain(['span', { class: 'pl-k menu button user-mention' }, 'a']), '["span",{"class":"pl-k user-mention"},"a"]');
  assert.equal(plain(['td', { align: 'right', colspan: '2', rowspan: '999999', 'data-line-number': '12', class: 'blob-num blob-num-addition' }]), '["td",{"class":"blob-num-addition","style":"text-align: right","colspan":2,"data-line":"12"}]');
  assert.equal(plain(['td', { align: 'right; background: url(x)' }]), '["td",{}]');
  assert.equal(plain(['input', { type: 'checkbox', checked: '' }]), '["input",{"type":"checkbox","checked":true,"disabled":true}]');
  assert.equal(built(['input', { type: 'password' }]), null);
  // 深い入れ子で、画面が止まらない
  let deep = '底';
  for (let i = 0; i < 500; i++) deep = ['blockquote', {}, deep];
  assert.ok(JSON.stringify(built(deep)).includes('底'));
});

test('リンクは http と https だけで、押すと、その場では開かずに、こちらに渡る', () => {
  const [tag, props, inside] = built(['a', { href: '/example/web-app/issues/7', onclick: 'x()', target: '_top' }, '#7']);
  assert.deepEqual([tag, props.href, props.title, inside, Object.keys(props)], ['a', 'https://github.com/example/web-app/issues/7', 'https://github.com/example/web-app/issues/7', '#7', ['href', 'title', 'onClick']]);
  let stopped = 0;
  props.onClick({ preventDefault: () => stopped++ });
  assert.deepEqual([stopped, opened], [1, ['https://github.com/example/web-app/issues/7']]);
  for (const href of ['javascript:alert(1)', ' JavaScript:alert(1)', 'java\nscript:alert(1)', 'data:text/html,x', 'file:///etc/hosts', 'x-apple.systempreferences:', '#top', '']) {
    assert.equal(linkOf(href, 'https://github.com/'), null, href);
    assert.deepEqual(built(['a', { href }, 'a']), ['a'], href);
  }
  const [picture, { src }] = built(['img', { src: 'https://camo.githubusercontent.com/a', onerror: 'x()', width: '99999', style: 'x' }]);
  assert.deepEqual([picture, src], ['Picture', 'https://camo.githubusercontent.com/a']);
});

test('見えない文字と、並びを逆にする文字は除き、絵文字は残す', () => {
  assert.deepEqual(clean({ a: ['x\u202Ey\u200B', { b: 'タグ\u{E0041}' }], c: 1, d: null }), { a: ['xy', { b: 'タグ' }], c: 1, d: null });
  assert.equal(clean('👨‍👩‍👧 ❤️ が'), '👨‍👩‍👧 ❤️ が');
});

test('会話は時間の順に並び、続いたコミットは 1 つにまとまり、行のコメントはそのレビューの下に入る', () => {
  const steps = stepsOf(login.timelineItems.nodes, login.reviewThreads.nodes);
  assert.deepEqual(steps.map(({ type, commits, threads }) => type + (commits?.length ?? '') + (threads?.length ?? '')), ['commits1', 'event', 'comment', 'review2', 'commits2', 'comment', 'comment', 'review0', 'event']);
  // もとのレビューが、まだ読んでいない前の分にある
  const [, , , ...rest] = login.timelineItems.nodes;
  const alone = stepsOf(rest.filter(({ __typename }) => __typename !== 'PullRequestReview'), login.reviewThreads.nodes);
  assert.equal(alone.filter(({ type }) => type === 'thread').length, 2);
  // 返信だけのレビューは、返信が会話に出るので、並べない
  assert.deepEqual(stepsOf([{ __typename: 'PullRequestReview', id: 'x', state: 'COMMENTED', bodyHTML: '', createdAt: '2031-01-01T00:00:00Z' }]), []);
  assert.equal(eventOf({ __typename: 'BrandNewEvent' }), null);
  assert.equal(eventOf({ __typename: 'ClosedEvent', actor: null, stateReason: 'NOT_PLANNED' }).text, '不明なユーザー が「対応しない」としてクローズしました');
});

test('前の分を読んだ後に動きがあっても、間が抜けない', () => {
  const page = (from, to, more = {}) => ({ nodes: Array.from({ length: to - from + 1 }, (_, i) => ({ id: from + i })), pageInfo: { hasPreviousPage: from > 1, startCursor: `c${from}` }, ...more });
  const ids = ({ nodes, start }) => [nodes[0].id, nodes.at(-1).id, nodes.length, start];
  const first = joined(null, page(41, 100));
  assert.deepEqual(ids(first), [41, 100, 60, 'c41']);
  const older = { nodes: [...page(1, 40).nodes, ...first.nodes], start: null };
  assert.deepEqual(ids(joined(older, page(46, 105))), [1, 105, 105, null]);
  assert.deepEqual(ids(joined(first, page(46, 105))), [41, 105, 65, 'c41']);
  // 消えたものは残さない。長く離れていて間が空いたら、届いた分だけに戻す
  assert.deepEqual(joined(older, { ...page(46, 105), nodes: page(46, 105).nodes.filter(({ id }) => id !== 100) }).nodes.some(({ id }) => id === 100), false);
  assert.deepEqual(ids(joined(older, page(200, 260))), [200, 260, 61, 'c200']);
  assert.deepEqual(joined(older, { nodes: [], pageInfo: { hasPreviousPage: false } }), { nodes: [], start: null });
});

test('日付と長さの言い方', () => {
  const now = Date.parse('2031-01-01T12:00:00Z');
  assert.deepEqual(['2031-01-01T11:59:30Z', '2031-01-01T09:00:00Z', '2030-12-30T12:00:00Z', ''].map((time) => ago(time, now)), ['たった今', '3 時間前', '2 日前', '']);
  assert.deepEqual([took('2031-01-01T00:00:00Z', '2031-01-01T00:02:10Z'), took('2031-01-01T00:00:00Z', '2031-01-01T00:00:09Z'), took('2031-01-01T00:00:00Z', '2031-01-01T02:03:00Z'), took(null)], ['2 分 10 秒', '9 秒', '2 時間 3 分', '']);
});

test('文は、日本語と英語で、同じキーと同じ値を持ち、使っているものが全部ある', () => {
  const values = (text) => [...new Set([...text.matchAll(/\{(\w+)/g)].map(([, name]) => name))].sort().join();
  assert.deepEqual(Object.keys(texts.en), Object.keys(texts.ja));
  for (const [key, text] of Object.entries(texts.ja)) assert.equal(values(texts.en[key]), values(text), key);
  speak(texts, 'en');
  assert.deepEqual([t('changed-files', { count: 1 }), t('changed-files', { count: 2 })], ['1 file', '2 files']);
  speak(texts, 'ja');
  const files = ['', 'page/'].flatMap((folder) => readdirSync(join(plugin, folder)).filter((name) => /\.(js|pl)$/.test(name)).map((name) => readFileSync(join(plugin, folder, name), 'utf8')));
  const source = files.join('\n');
  const used = [...source.matchAll(/\bt\('([\w-]+)'/g), ...source.matchAll(/\bproblem\('([\w-]+)'/g)].map(([text, key]) => (text.startsWith('problem') ? `problem-${key}` : key));
  for (const key of used) assert.ok(key in texts.ja, key);
  // 名前を組み立てるもの（state-<これ>）は、頭だけで見る
  const heads = [...source.matchAll(/\bt\(`([\w-]+-)\$\{/g)].map(([, head]) => head);
  const unused = Object.keys(texts.ja).filter((key) => !used.includes(key) && !heads.some((head) => key.startsWith(head)) && !key.startsWith('problem-'));
  assert.deepEqual(unused, [], '使っていない文');
});
