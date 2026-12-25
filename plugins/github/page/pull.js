// PR の返事から、画面に出すものを決める。文字は返さず、texts.json のキーを返す（画面の部品を使わないので、そのまま試せる）

/** チェックの結果 → まとめる先。知らないものは、見落とさないように failed */
const RESULTS = { SUCCESS: 'passed', NEUTRAL: 'skipped', SKIPPED: 'skipped', STALE: 'skipped', COMPLETED: 'skipped' };

/** チェック 1 つ。state は failed・running・passed・skipped、word は texts.json の「check-<word>」 */
function checkOf(one) {
  if (one.__typename === 'StatusContext') {
    const state = { SUCCESS: 'passed', PENDING: 'running', EXPECTED: 'running' }[one.state] ?? 'failed';
    return { id: one.id, name: one.context, group: '', state, word: state, detail: one.description ?? '', url: one.targetUrl, start: one.createdAt, end: null, job: null, run: null };
  }
  const { status, conclusion, checkSuite } = one;
  const workflow = checkSuite?.workflowRun;
  const actions = checkSuite?.app?.slug === 'github-actions';
  const state = status === 'COMPLETED' ? (RESULTS[conclusion] ?? 'failed') : 'running';
  const word = status !== 'COMPLETED' ? (status === 'IN_PROGRESS' ? 'running' : 'waiting') : ({ CANCELLED: 'cancelled', TIMED_OUT: 'late', ACTION_REQUIRED: 'asking' }[conclusion] ?? state);
  return {
    id: one.id,
    name: one.name,
    group: workflow?.workflow?.name ?? checkSuite?.app?.name ?? '',
    state,
    word,
    detail: one.title ?? '',
    url: one.detailsUrl,
    start: one.startedAt,
    end: one.completedAt,
    // 記録を読めるのは、GitHub Actions のジョブだけ。番号は、CheckRun と同じ
    job: actions ? one.databaseId : null,
    run: actions ? (workflow?.databaseId ?? null) : null,
    event: workflow?.event ?? '',
  };
}

const ORDER = ['failed', 'running', 'passed', 'skipped'];

/** PR のチェック。落ちたもの・動いているもの・通ったもの・飛ばしたものの順。 */
export function checksOf(pull) {
  const latest = new Map();
  for (const one of pull.statusCheckRollup?.contexts?.nodes ?? []) {
    const check = checkOf(one);
    // 同じものが 2 回動いていたら（同じ出来事で動かし直したとき）、新しいほう
    const key = [check.group, check.name, check.event ?? 'status'].join('\n');
    const before = latest.get(key);
    if (!before || (check.start ?? '') >= (before.start ?? '')) latest.set(key, check);
  }
  return [...latest.values()].sort((a, b) => ORDER.indexOf(a.state) - ORDER.indexOf(b.state) || a.group.localeCompare(b.group) || a.name.localeCompare(b.name));
}

/** まとめた数。{ failed, running, passed, skipped } */
export function countsOf(pull) {
  const counts = { failed: 0, running: 0, passed: 0, skipped: 0 };
  const contexts = pull.statusCheckRollup?.contexts;
  if (contexts?.nodes) for (const { state } of checksOf(pull)) counts[state]++;
  // 一覧では、数だけを聞いている
  for (const { state, count } of [...(contexts?.checkRunCountsByState ?? []), ...(contexts?.statusContextCountsByState ?? [])]) {
    const running = ['QUEUED', 'IN_PROGRESS', 'PENDING', 'WAITING', 'REQUESTED', 'EXPECTED'].includes(state);
    counts[running ? 'running' : (RESULTS[state] ?? 'failed')] += count;
  }
  return counts;
}

/** 全部をまとめた 1 つの状態。チェックが無ければ null */
export function rollupOf(pull) {
  const { failed, running, passed, skipped } = countsOf(pull);
  return failed ? 'failed' : running ? 'running' : passed || skipped ? 'passed' : null;
}

/** 状態。texts.json の「state-<これ>」 */
export function stateOf({ __typename, state, isDraft, stateReason }) {
  if (state === 'MERGED') return 'merged';
  if (state === 'CLOSED') return __typename === 'Issue' ? (stateReason === 'NOT_PLANNED' ? 'dropped' : stateReason === 'DUPLICATE' ? 'duplicate' : 'done') : 'closed';
  return isDraft ? 'draft' : 'open';
}

const same = (a, b) => (a ?? '').toLowerCase() === (b ?? '').toLowerCase();

/**
 * 今いるブランチの PR。git の設定で番号が分かっていれば（here.pull）、それ。ブランチの名前は使い回されるので、同じ持ち主のもののうち、開いているもの、
 * 無ければ、このブランチでつないだもの、それも無ければ新しいもの。既定のブランチは、昔、main から出した PR を、いつまでも出さない。つながりから外したものは、出さない。
 */
export function pullOf(repository, here) {
  if (!repository || !here) return null;
  const off = ({ number }) => (here.links ?? []).some((one) => one.off && one.number === number && same(one.repo, here.repo));
  // 番号で聞いたもの。git の設定にあったものか、つないだもの
  const known = repository.pullRequest && !off(repository.pullRequest) ? repository.pullRequest : null;
  if (known && here.pull) return known;
  const own = (repository.pullRequests?.nodes ?? []).filter((pull) => same(pull.headRepositoryOwner?.login, here.from.split('/')[0]) && !off(pull));
  const open = own.find(({ state }) => state === 'OPEN');
  return open ?? known ?? (here.head === repository.defaultBranchRef?.name ? null : (own[0] ?? null));
}

/** 出している PR のほかに、今のブランチから次の PR を作れるか。終わった PR の続きをしているときと、ほかのブランチの PR をつないであるとき */
export const goesOn = (pull, here) =>
  (pull.state !== 'OPEN' || (!here.pull && ![pull.headRefName, here.work?.base].includes(here.head))) && !!here.work?.oid && here.work.oid !== pull.headRefOid && here.work.count > 0;

/** レビューをする人と、その答え。[{ name, word }]。word は texts.json の「review-<これ>」 */
export function reviewersOf({ latestOpinionatedReviews, reviewRequests }) {
  const answers = { APPROVED: 'approved', CHANGES_REQUESTED: 'changes', DISMISSED: 'dismissed' };
  const asked = (reviewRequests?.nodes ?? []).map(({ requestedReviewer: one }) => one?.login ?? one?.slug).filter(Boolean);
  const said = (latestOpinionatedReviews?.nodes ?? []).filter(({ author }) => author && !asked.includes(author.login));
  return [...said.map(({ state, author }) => ({ name: author.login, word: answers[state] ?? 'commented' })), ...asked.map((name) => ({ name, word: 'asked' }))];
}

/**
 * マージできるか。{ word, tone }。word は texts.json の「merge-<これ>」。
 * GitHub は、理由を 1 つの値（BLOCKED など）でしか返さないので、分かるものは、ほかの項目から言い当てる。
 */
export function mergeOf(pull) {
  const say = (word, tone = 'muted') => ({ word, tone });
  if (pull.state !== 'OPEN') return null;
  if (pull.isInMergeQueue) return say('queued');
  if (pull.mergeable === 'CONFLICTING' || pull.mergeStateStatus === 'DIRTY') return say('conflict', 'error');
  if (pull.isDraft) return say('draft');
  if (pull.autoMergeRequest) return say('auto');
  const { failed, running } = countsOf(pull);
  switch (pull.mergeStateStatus) {
    case 'CLEAN':
    case 'HAS_HOOKS':
      return say('ready', 'done');
    case 'UNSTABLE':
      return say(failed ? 'ready-failed' : 'ready-running', failed ? 'warning' : 'done');
    case 'BEHIND':
      return say('behind', 'warning');
    case 'BLOCKED':
      if (pull.reviewDecision === 'CHANGES_REQUESTED') return say('changes', 'warning');
      if (failed) return say('failed', 'error');
      if (running) return say('running');
      return say(pull.reviewDecision === 'REVIEW_REQUIRED' ? 'review' : 'blocked', 'warning');
    default:
      return say('unknown');
  }
}

/** 何秒後に聞き直すか。動いているチェックがあれば短く、終わった PR なら長く */
export function paceOf(pull) {
  if (!pull) return 60;
  if (pull.state !== 'OPEN') return 300;
  return countsOf(pull).running || pull.mergeStateStatus === 'UNKNOWN' ? 15 : 60;
}

/** つないだ Issue を、マージのときに閉じる書き方（GitHub が読む言葉なので、訳さない）。もう書いてあれば、足さない。番号があるだけでは、閉じない */
export function closing({ links = [], repo }, body = '') {
  const named = (one) => (same(one.repo, repo) ? `#${one.number}` : `${one.repo}#${one.number}`);
  const closes = (one) => {
    const names = [named(one), `${one.repo}#${one.number}`, `https://${one.host}/${one.repo}/issues/${one.number}`].join('|').replaceAll('.', '\\.');
    return new RegExp(`\\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?):?\\s+(?:${names})(?!\\d)`, 'i').test(body);
  };
  const left = links.filter((one) => one.view === 'issue' && !one.off && !closes(one));
  return [body.trimEnd(), left.map((one) => `Closes ${named(one)}`).join('\n')].filter(Boolean).join('\n\n');
}

/** 新しい PR の、初めの題と本文。コミットが 1 つなら、その文。ひな形があれば、本文はそれ */
export function firstWords({ work, branch, ...here }, template) {
  const commits = work?.commits ?? [];
  const [only] = commits;
  // feat/fix-login → Fix login
  const words = branch.replace(/^.*\//, '').replace(/[-_]+/g, ' ').trim();
  const title = commits.length === 1 ? only.title : words.charAt(0).toUpperCase() + words.slice(1);
  const body = commits.length === 1 ? only.body : commits.map((commit) => `- ${commit.title}`).join('\n');
  return { title, body: closing(here, template ?? body) };
}

/** GitHub のリンクのうち、タブの中で開けるもの（PR と Issue）なら、その画面 */
export function viewOf(url, host) {
  const [, repo, kind, number] = new RegExp(`^https://${host.replaceAll('.', '\\.')}/([\\w.-]+/[\\w.-]+)/(pull|issues)/(\\d+)/?(?:#.*)?$`).exec(url) ?? [];
  return repo ? { view: kind === 'pull' ? 'pull' : 'issue', host, repo, number: Number(number), title: `#${number}` } : null;
}

/** PR か Issue を見せる・作る画面か。タブに覚えたものは、CLI からも渡せるので、使う前に形を確かめる */
export function isView(kept) {
  const { view, host, repo, number } = kept ?? {};
  if (typeof host !== 'string' || typeof repo !== 'string' || !/^[\w.-]+$/.test(host) || !/^[\w.-]+\/[\w.-]+$/.test(repo)) return false;
  return view === 'new' || (['pull', 'issue'].includes(view) && Number.isInteger(number));
}
