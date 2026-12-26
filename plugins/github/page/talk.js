// PR と Issue の会話。本文・コメント・レビュー・行のコメント・起きたことを、時間の順に並べる
import { useMemo, useRef, useState } from './vendor/hooks.js';
import { ago, browse, html, load, t, when } from './base.js';
import { Markup } from './markup.js';
import { Button, Icon, IconButton, Menu } from './parts.js';

const isBot = (author) => author?.__typename === 'Bot';
const nameOf = (author) => author?.login ?? t('nobody');

/** 起きたこと 1 つの、アイコンと文。知らないものは null（出さない） */
export function eventOf(one) {
  const { __typename: type, source, label, assignee, requestedReviewer } = one;
  const who = one.actor?.login ?? t('nobody');
  const say = (icon, key, values = {}) => ({ icon, text: t(`event-${key}`, { who, ...values }) });
  const reviewer = requestedReviewer?.login ?? requestedReviewer?.slug ?? '';
  switch (type) {
    case 'MergedEvent': return say('merged', 'merged', { base: one.mergeRefName });
    case 'ClosedEvent': return say('closed', one.stateReason === 'NOT_PLANNED' ? 'dropped' : one.stateReason === 'DUPLICATE' ? 'duplicate' : 'closed');
    case 'ReopenedEvent': return say('open', 'reopened');
    case 'ReadyForReviewEvent': return say('eye', 'ready');
    case 'ConvertToDraftEvent': return say('draft', 'draft');
    case 'HeadRefForcePushedEvent': return say('commit', 'forced', { commit: one.afterCommit?.abbreviatedOid ?? '' });
    case 'HeadRefDeletedEvent': return say('close', 'branch-deleted', { branch: one.headRefName });
    case 'ReviewRequestedEvent': return say('eye', 'asked', { reviewer });
    case 'ReviewDismissedEvent': return say('skip', 'dismissed');
    case 'RenamedTitleEvent': return say('edit', 'renamed', { before: one.previousTitle, after: one.currentTitle });
    case 'BaseRefChangedEvent': return say('edit', 'base', { before: one.previousRefName, after: one.currentRefName });
    case 'CrossReferencedEvent': return { ...say('link', 'referenced'), about: source };
    case 'AutoMergeEnabledEvent': return say('merged', 'auto-on');
    case 'AutoMergeDisabledEvent': return say('merged', 'auto-off');
    case 'AssignedEvent': return say('plus', 'assigned', { assignee: assignee?.login ?? '' });
    case 'UnassignedEvent': return say('skip', 'unassigned', { assignee: assignee?.login ?? '' });
    case 'LabeledEvent': return say('plus', 'labeled', { label: label.name });
    case 'UnlabeledEvent': return say('skip', 'unlabeled', { label: label.name });
    case 'MarkedAsDuplicateEvent': return say('skip', 'duplicate');
    default: return null;
  }
}

/**
 * 前に並べていたものに、新しく届いた終わりの分をつなぐ。{ nodes, start }。start は、続き（前の分）を読む場所で、無ければ null。
 * 終わりの何十件かだけが届くので、動きがあると、始まりがずれる。間が空いてしまったら、届いた分だけに戻す。
 */
export function joined(before, { nodes, pageInfo }) {
  const at = before ? before.nodes.findIndex(({ id }) => id === nodes[0]?.id) : -1;
  return at < 0 ? { nodes, start: pageInfo.hasPreviousPage ? pageInfo.startCursor : null } : { nodes: [...before.nodes.slice(0, at), ...nodes], start: before.start };
}

/** 並べるもの。続けて積まれたコミットは 1 つにまとめ、行のコメントは、そのレビューの下に入れる */
export function stepsOf(nodes, threads = []) {
  const steps = [];
  const placed = new Set();
  for (const one of nodes) {
    if (!one?.__typename) continue;
    if (one.__typename === 'PullRequestCommit') {
      const last = steps.at(-1);
      if (last?.type === 'commits') last.commits.push(one.commit);
      else steps.push({ type: 'commits', id: one.commit.oid, at: one.commit.committedDate, commits: [one.commit] });
    } else if (one.__typename === 'IssueComment') steps.push({ type: 'comment', id: one.id, at: one.createdAt, author: one.author, comment: one });
    else if (one.__typename === 'PullRequestReview') {
      const own = threads.filter(({ comments }) => comments.nodes[0]?.pullRequestReview?.id === one.id);
      own.forEach(({ id }) => placed.add(id));
      // 返信だけのレビューは、返信が元の会話に出るので、並べない
      if (own.length || one.bodyHTML || one.state !== 'COMMENTED') steps.push({ type: 'review', id: one.id, at: one.submittedAt ?? one.createdAt, author: one.author, comment: one, threads: own });
    } else {
      const event = eventOf(one);
      if (event) steps.push({ type: 'event', id: `${one.__typename} ${one.createdAt} ${steps.length}`, at: one.createdAt, ...event });
    }
  }
  // もとのレビューが、読んだ分より前にあるもの
  for (const thread of threads) if (!placed.has(thread.id) && thread.comments.nodes.length) steps.push({ type: 'thread', id: thread.id, at: thread.comments.nodes[0].createdAt, author: thread.comments.nodes[0].author, thread });
  return steps.sort((a, b) => Date.parse(a.at) - Date.parse(b.at));
}

/** コメント 1 つ。note は、名前の後ろに付ける文 */
export function Comment({ comment, author, host, onLink, note, minor }) {
  const [open, setOpen] = useState(!comment.isMinimized);
  return html`
    <article class=${`comment ${minor ? 'minor' : ''}`}>
      <header>
        <b>${nameOf(author)}</b>${isBot(author) && html`<span class="tag">${t('bot')}</span>`}
        <span class="muted">${note} <span title=${when(comment.submittedAt ?? comment.createdAt)}>${ago(comment.submittedAt ?? comment.createdAt)}</span>${comment.lastEditedAt && html`・<span title=${when(comment.lastEditedAt)}>${t('edited')}</span>`}</span>
        <span class="grow"></span>
        ${comment.url && html`<${IconButton} icon="link" label=${t('open-in-browser')} onClick=${() => void browse(comment.url)} />`}
      </header>
      ${open ? comment.bodyHTML && html`<${Markup} source=${comment.bodyHTML} host=${host} onLink=${onLink} />` : html`<button type="button" tabindex="0" class="plain muted" onClick=${() => setOpen(true)}>${t('show-hidden')}</button>`}
    </article>
  `;
}

/** 差分の切れ端の、終わりの何行か（どの行への話か） */
export function Hunk({ hunk, rows = 6 }) {
  const lines = (hunk ?? '').split('\n').filter((line, i) => i > 0 || !line.startsWith('@@')).slice(-rows);
  if (!lines.length) return null;
  return html`<pre class="hunk">${lines.map((line) => html`<span class=${{ '+': 'added', '-': 'removed' }[line[0]] ?? ''}>${line || ' '}</span>`)}</pre>`;
}

export function Thread({ thread, host, onLink }) {
  const [open, setOpen] = useState(!thread.isResolved);
  const line = thread.line ?? thread.originalLine;
  const [first] = thread.comments.nodes;
  return html`
    <div class=${`thread ${thread.isResolved ? 'resolved' : ''}`}>
      <button type="button" tabindex="0" class="plain where" aria-expanded=${open} onClick=${() => setOpen(!open)}>
        <span class=${`fold ${open ? 'open' : ''}`}><${Icon} name="down" size=${12} /></span><code>${thread.path}${line ? `:${line}` : ''}</code>
        ${thread.isOutdated && html`<span class="tag">${t('outdated')}</span>`}${thread.isResolved && html`<span class="tag">${t('resolved')}</span>`}
        <span class="grow"></span><span class="muted">${thread.comments.totalCount}</span>
      </button>
      ${open && html`<${Hunk} hunk=${first?.diffHunk} />${thread.comments.nodes.map((comment) => html`<${Comment} key=${comment.id} comment=${comment} author=${comment.author} host=${host} onLink=${onLink} minor />`)}`}
    </div>
  `;
}

const VERDICTS = { APPROVED: ['check', 'approved'], CHANGES_REQUESTED: ['close', 'changes'], DISMISSED: ['skip', 'dismissed'], COMMENTED: ['chat', 'commented'], PENDING: ['edit', 'pending'] };

function Step({ step, host, onLink }) {
  const [open, setOpen] = useState(false);
  if (step.type === 'comment') return html`<${Comment} comment=${step.comment} author=${step.author} host=${host} onLink=${onLink} />`;
  if (step.type === 'thread') return html`<${Thread} thread=${step.thread} host=${host} onLink=${onLink} />`;
  if (step.type === 'review') {
    const [icon, word] = VERDICTS[step.comment.state] ?? VERDICTS.COMMENTED;
    return html`
      <div class=${`review ${word}`}>
        <${Comment} comment=${step.comment} author=${step.author} host=${host} onLink=${onLink} note=${html`<span class=${`verdict ${word}`}><${Icon} name=${icon} size=${12} />${t(`said-${word}`)}</span>`} />
        ${step.threads.map((thread) => html`<${Thread} key=${thread.id} thread=${thread} host=${host} onLink=${onLink} />`)}
      </div>
    `;
  }
  if (step.type === 'commits') {
    const { commits } = step;
    const row = (commit) => html`<li key=${commit.oid}><button type="button" tabindex="0" class="plain" onClick=${() => onLink(commit.url)}><code>${commit.abbreviatedOid}</code> ${commit.messageHeadline}</button></li>`;
    return html`
      <div class="event"><${Icon} name="commit" size=${14} />${commits.length === 1 ? html`<ul>${row(commits[0])}</ul>` : html`<div><button type="button" tabindex="0" class="plain" aria-expanded=${open} onClick=${() => setOpen(!open)}>${t('commits', { count: commits.length })} <span class="muted">${commits.at(-1).messageHeadline}</span></button>${open && html`<ul>${commits.map(row)}</ul>`}</div>`}</div>
    `;
  }
  return html`
    <div class="event"><${Icon} name=${step.icon} size=${14} /><div>${step.text}${step.about && html` <button type="button" tabindex="0" class="plain link" onClick=${() => onLink(step.about.url)}>${step.about.repository.nameWithOwner}#${step.about.number} ${step.about.title}</button>`} <span class="muted" title=${when(step.at)}>${ago(step.at)}</span></div></div>
  `;
}

/**
 * 会話。one は PR か Issue。name は load.pl の名前（pull か issue）で、前の分を読むときに使う。
 * 並べる順と、出さないものは、見る人の好みなので、ページが覚える（look）。
 */
export function Talk({ one, name, host, onLink, look, onLook }) {
  /** 並べているもの。前の分を読むと、前に足す */
  const known = useRef(null);
  useMemo(() => (known.current = joined(known.current, one.timelineItems)), [one.timelineItems]);
  const { nodes, start } = known.current;
  const [reading, setReading] = useState(false);
  const back = async () => {
    setReading(true);
    const { said } = await load(120, name, host, one.repository.nameWithOwner, one.number, start);
    const found = said?.data?.repository?.[name === 'pull' ? 'pullRequest' : 'issue'];
    // 待っている間に届いたものの前に足す
    if (found) known.current = { nodes: [...found.timelineItems.nodes, ...known.current.nodes], start: joined(null, found.timelineItems).start };
    setReading(false);
  };
  const all = stepsOf(nodes, one.reviewThreads?.nodes);
  const shown = all
    .filter(({ author }) => !look.noBots || !isBot(author))
    .map((step) => (look.noResolved && step.threads ? { ...step, threads: step.threads.filter(({ isResolved }) => !isResolved) } : step))
    .filter((step) => !look.noResolved || !step.thread?.isResolved);
  if (look.newest) shown.reverse();
  const more = start && html`<p class="more"><${Button} busy=${reading} label=${reading ? t('loading') : t('older')} disabled=${reading} onClick=${back} /></p>`;
  const set = (key) => ({ selected: !!look[key], onClick: () => onLook({ ...look, [key]: !look[key] }) });
  const body = html`<${Comment} comment=${{ ...one, url: null, lastEditedAt: null }} author=${one.author} host=${host} onLink=${onLink} />`;
  return html`
    <div class="talk">
      <div class="row tools"><span class="grow"></span><${Menu} label=${t('talk-look')} icon="more" items=${[{ label: t('newest-first'), ...set('newest') }, { label: t('hide-bots'), lined: true, ...set('noBots') }, one.reviewThreads && { label: t('hide-resolved'), ...set('noResolved') }]} /></div>
      ${one.bodyHTML ? body : html`<p class="note">${t('no-body')}</p>`}
      ${one.reviewThreads?.totalCount > one.reviewThreads?.nodes.length && html`<p class="note">${t('threads-cut', { count: one.reviewThreads.totalCount })}</p>`}
      ${!look.newest && more}
      ${shown.map((step) => html`<${Step} key=${step.id} step=${step} host=${host} onLink=${onLink} />`)}
      ${look.newest && more}
    </div>
  `;
}
