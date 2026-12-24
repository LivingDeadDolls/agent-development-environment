// タブの画面。一覧と、PR・Issue 1 つ。何を見せているかは、タブに覚えておく（アプリを開き直しても残る。CLI の github open も、これを渡す）
import { useEffect, useState } from './vendor/hooks.js';
import { ago, begin, browse, html, number, run, t, useLoad, when } from './base.js';
import { CheckCounts, Checks } from './checks.js';
import { keepView, Labels, List, readView } from './list.js';
import { Icon, IconButton, Menu, Problem, State } from './parts.js';
import { isView, mergeOf, paceOf, reviewersOf, stateOf, viewOf } from './pull.js';
import { Talk } from './talk.js';

function Head({ one, busy, reload, children }) {
  return html`
    <div class="page-head">
      <div class="row">
        <${State} word=${stateOf(one)} issue=${one.__typename === 'Issue'} />
        <span class="muted">${one.repository.nameWithOwner} #${one.number}</span>
        <span class="grow"></span>
        <${IconButton} icon="reload" label=${t('reload')} disabled=${busy} onClick=${reload} />
        <${IconButton} icon="link" label=${t('open-in-browser')} onClick=${() => void browse(one.url)} />
        <${Menu} label=${t('pull-menu')} items=${[{ label: t('copy-link'), icon: 'copy', onClick: () => void run('copy', one.url) }]} />
      </div>
      <h1>${one.title}</h1>
      ${children}
    </div>
  `;
}

/** 読み終えたら、タブの名前を、番号と題にする */
const useName = (one, state, onChange) =>
  useEffect(() => {
    const title = one && `#${one.number} ${one.title}`;
    if (title && title !== state.title) onChange({ ...state, title });
  }, [one?.title]);

const by = (one) => html`${t('opened-by', { who: one.author?.login ?? t('nobody') })} <span title=${when(one.createdAt)}>${ago(one.createdAt)}</span>`;

function Pull({ state, onChange, onLink, look, onLook }) {
  const { host, repo, number: id, tab = 'talk' } = state;
  const { said, problem, busy, reload } = useLoad(({ said }) => paceOf(said?.data?.repository?.pullRequest), 'pull', host, repo, id);
  const pull = said?.data?.repository?.pullRequest;
  useName(pull, state, onChange);
  if (!pull) return problem ? html`<${Problem} problem=${problem} onRetry=${reload} />` : html`<p class="note">${t('loading')}</p>`;
  const merge = mergeOf(pull);
  const people = reviewersOf(pull);
  const tabs = { talk: t('tab-talk'), checks: html`${t('checks')} <${CheckCounts} pull=${pull} />` };
  return html`
    ${problem && html`<${Problem} problem=${problem} onRetry=${reload} />`}
    <${Head} one=${pull} busy=${busy} reload=${reload}>
      <p class="muted branches">${by(pull)}・<code>${pull.baseRefName}</code> ← <code>${pull.isCrossRepository ? `${pull.headRepositoryOwner?.login ?? '?'}:` : ''}${pull.headRefName}</code></p>
      <p class="muted">${t('changed-files', { count: pull.changedFiles })} <span class="plus">+${number(pull.additions)}</span> <span class="minus">−${number(pull.deletions)}</span> <${Labels} labels=${pull.labels} /></p>
      ${people.length > 0 && html`<p class="muted people">${t('reviews')}: ${people.map(({ name, word }) => html`<span key=${name} class=${`who ${word}`} title=${t(`review-${word}`)}><${Icon} name=${{ approved: 'check', changes: 'close', asked: 'dot', dismissed: 'skip' }[word] ?? 'chat'} size=${12} />${name}</span>`)}</p>`}
      ${merge && html`<p class=${`band ${merge.tone}`}>${t(`merge-${merge.word}`, { base: pull.baseRefName })}</p>`}
    <//>
    <div class="views" role="tablist">${Object.entries(tabs).map(([name, label]) => html`<button type="button" role="tab" tabindex="0" aria-selected=${tab === name} onClick=${() => onChange({ ...state, tab: name })}>${label}</button>`)}</div>
    ${tab === 'talk' && html`<${Talk} key=${pull.id} one=${pull} name="pull" host=${host} onLink=${onLink} look=${look} onLook=${onLook} />`}
    ${tab === 'checks' && (pull.statusCheckRollup ? html`<${Checks} host=${host} pull=${pull} />` : html`<p class="empty">${t('no-checks')}</p>`)}
  `;
}

function Issue({ state, onChange, onLink, look, onLook }) {
  const { host, repo, number: id } = state;
  const { said, problem, busy, reload } = useLoad(() => 120, 'issue', host, repo, id);
  const issue = said?.data?.repository?.issue;
  useName(issue, state, onChange);
  if (!issue) return problem ? html`<${Problem} problem=${problem} onRetry=${reload} />` : html`<p class="note">${t('loading')}</p>`;
  const pulls = issue.closedByPullRequestsReferences?.nodes ?? [];
  return html`
    ${problem && html`<${Problem} problem=${problem} onRetry=${reload} />`}
    <${Head} one=${issue} busy=${busy} reload=${reload}>
      <p class="muted">${by(issue)}${issue.milestone && html`・${issue.milestone.title}`} <${Labels} labels=${issue.labels} /></p>
      ${issue.assignees.nodes.length > 0 && html`<p class="muted">${t('assignees')}: ${issue.assignees.nodes.map(({ login }) => login).join(', ')}</p>`}
      ${pulls.map((pull) => html`<p class="muted" key=${pull.url}><button type="button" tabindex="0" class="plain link" onClick=${() => onLink(pull.url)}>#${pull.number} ${pull.title}</button> ${t(`state-${stateOf(pull)}`)}</p>`)}
    <//>
    <${Talk} key=${issue.id} one=${issue} name="issue" host=${host} onLink=${onLink} look=${look} onLook=${onLook} />
  `;
}

function Main({ first, list: before, look: liked }) {
  const [state, setState] = useState(first);
  /** 戻る先。タブには覚えない */
  const [past, setPast] = useState([]);
  const [list, setList] = useState(before);
  const [look, setLook] = useState(liked);
  const show = (next) => {
    setState(next);
    // title は、タブの名前になる
    void plugin.save(next.view === 'list' ? { view: 'list' } : next).catch(() => {});
  };
  const go = (next) => {
    setPast([...past, state]);
    show(next);
  };
  const back = () => {
    show(past.at(-1) ?? { view: 'list' });
    setPast(past.slice(0, -1));
  };
  const link = (url) => {
    const next = state.host && viewOf(url, state.host);
    if (next) go(next);
    else void browse(url);
  };
  const like = (next) => {
    setLook(next);
    void run('keep', 'look', JSON.stringify(next)).catch(() => {});
  };
  if (state.view === 'list')
    return html`<main class="page list-page"><${List} state=${list} onChange=${(next) => (setList(next), void keepView(next))} onOpen=${go} /></main>`;
  const Shown = state.view === 'pull' ? Pull : Issue;
  return html`
    <main class="page">
      <div class="inner">
        <button type="button" tabindex="0" class="plain muted back" onClick=${back}><${Icon} name="back" size=${12} />${past.length && past.at(-1).view !== 'list' ? past.at(-1).title : t('back-to-list')}</button>
        <${Shown} key=${`${state.view} ${state.host} ${state.repo} ${state.number}`} state=${state} onChange=${show} onLink=${link} look=${look} onLook=${like} />
      </div>
    </main>
  `;
}

await begin(async () => {
  const [kept, list, look] = await Promise.all([plugin.load(), readView(), run('keep', 'look').then((said) => JSON.parse(said || '{}'), () => ({}))]);
  const first = isView(kept) ? { ...kept, title: typeof kept.title === 'string' ? kept.title : `#${kept.number}` } : { view: 'list' };
  return html`<${Main} first=${first} list=${{ kind: 'pulls', name: 'mine', ...list }} look=${look} />`;
});
