// タブの画面。一覧と、PR・Issue 1 つ。何を見せているかは、タブに覚えておく（アプリを開き直しても残る。CLI の github open も、これを渡す）
import { useEffect, useState } from './vendor/hooks.js';
import { ago, begin, browse, html, number, run, t, useLoad, when } from './base.js';
import { Notices, Writer, writer } from './act.js';
import { CheckCounts, Checks } from './checks.js';
import { Code } from './code.js';
import { keepView, Labels, List, readView } from './list.js';
import { useChoices } from './choose.js';
import { Giving, useGive } from './give.js';
import { NewIssue, useIssue } from './issue.js';
import { canWrite, Rerun, Standing, useActions } from './merge.js';
import { Button, Icon, IconButton, Menu, Problem, State } from './parts.js';
import { isView, paceOf, reviewersOf, stateOf, viewOf } from './pull.js';
import { StartNow, useStart } from './start.js';
import { lookItems, Talk } from './talk.js';
import { Editing, Now, useEdit } from './thread.js';

/** 題と、リンク・操作のメニュー。acts は、{ button, main, items, dialog } の並び（useActions など） */
function Head({ one, kind, place, busy, reload, write, acts, children }) {
  const edit = useEdit({ place, write, id: one.id, kind, key: 'title', part: 'title' });
  return html`
    <div class="page-head">
      <div class="row">
        <${State} word=${stateOf(one)} issue=${one.__typename === 'Issue'} />
        <span class="muted">${one.repository.nameWithOwner} #${one.number}</span>
        <span class="grow"></span>
        <${IconButton} icon="reload" label=${t('reload')} disabled=${busy} onClick=${reload} />
        <${IconButton} icon="link" label=${t('open-in-browser')} onClick=${() => void browse(one.url)} />
        ${acts.map(({ button, main }) => html`${button}${main}`)}
        <${Menu} label=${t('pull-menu')} items=${[{ label: t('copy-link'), icon: 'copy', onClick: () => void run('copy', one.url) }, one.viewerCanUpdate && edit.begin && { label: t('edit-title'), icon: 'edit', onClick: () => void edit.begin() }, ...acts.flatMap(({ items = [] }) => items)]} />
        ${acts.map(({ dialog }) => dialog)}
      </div>
      ${edit.text === undefined ? html`<h1>${one.title}</h1>` : html`<${Writer} own=${edit.own} place=${place} submit=${t('save')} hint=${t('pull-title')} autofocus onSend=${edit.save} onCancel=${edit.cancel}><${Now} text=${edit.now} /><//>`}
      ${children}
    </div>
  `;
}

/** PR の頭。acting は、操作に要るもの（useActions） */
function PullHead({ acting, ...rest }) {
  const { one, place, write } = rest;
  return html`<${Head} ...${rest} acts=${[useStart({ one, place }), useActions(acting), useChoices({ one, place, write, reviewers: canWrite(acting.place) })]} />`;
}
/** Issue の頭。look は、会話の表示方法の行 */
function IssueHead({ look, ...rest }) {
  const { one, place, write } = rest;
  return html`<${Head} ...${rest} acts=${[useStart({ one, place, primary: one.state === 'OPEN' }), useChoices({ one, place, write }), useIssue({ issue: one, place, write }), { items: look }]} />`;
}

/** 読み終えたら、タブの名前を、番号と題にする */
const useName = (one, state, onChange) =>
  useEffect(() => {
    const title = one && `#${one.number} ${one.title}`;
    if (title && title !== state.title) onChange({ ...state, title });
  }, [one?.title]);

const by = (one) => html`${t('opened-by', { who: one.author?.login ?? t('nobody') })} <span title=${when(one.createdAt)}>${ago(one.createdAt)}</span>`;

function Pull({ state, onChange, onLink, look, onLook, starting }) {
  const { host, repo, number: id, tab = 'talk' } = state;
  const { said, problem, busy, reload } = useLoad(({ said }) => paceOf(said?.data?.repository?.pullRequest), 'pull', host, repo, id);
  const pull = said?.data?.repository?.pullRequest;
  useName(pull, state, onChange);
  const place = { host, repo, number: id };
  const write = writer(place, reload);
  const { giving, dialog } = useGive({ one: pull, place, write });
  if (!pull) return problem ? html`<${Problem} problem=${problem} onRetry=${reload} />` : html`<p class="note">${t('loading')}</p>`;
  const people = reviewersOf(pull);
  const repository = said.data.repository;
  const talked = pull.totalCommentsCount > 0 || pull.reviewThreads.nodes.some(({ isResolved }) => !isResolved);
  const tabs = { talk: t('tab-talk'), code: html`${t('tab-code')} <span class="count">${pull.changedFiles}</span>`, checks: html`${t('checks')} <${CheckCounts} pull=${pull} />` };
  return html`
    <${Giving.Provider} value=${giving}><${Editing} key=${pull.id} id=${pull.id}>
    ${problem && html`<${Problem} problem=${problem} onRetry=${reload} />`}
    <${PullHead} one=${pull} kind="pull" place=${place} busy=${busy} reload=${reload} write=${write} acting=${{ host, pull, place: repository, write, look, onLook }}>
      <p class="muted branches">${by(pull)}・<code>${pull.baseRefName}</code> ← <code>${pull.isCrossRepository ? `${pull.headRepositoryOwner?.login ?? '?'}:` : ''}${pull.headRefName}</code></p>
      <p class="muted">${t('changed-files', { count: pull.changedFiles })} <span class="plus">+${number(pull.additions)}</span> <span class="minus">−${number(pull.deletions)}</span> <${Labels} labels=${pull.labels} /></p>
      ${people.length > 0 && html`<p class="muted people">${t('reviews')}: ${people.map(({ name, word }) => html`<span key=${name} class=${`who ${word}`} title=${t(`review-${word}`)}><${Icon} name=${{ approved: 'check', changes: 'close', asked: 'dot', dismissed: 'skip' }[word] ?? 'chat'} size=${12} />${name}</span>`)}</p>`}
      <${Standing} host=${host} pull=${pull} place=${repository} write=${write} />
    <//>
    <div class="views">
      <div class="grow" role="tablist">${Object.entries(tabs).map(([name, label]) => html`<button type="button" role="tab" tabindex="0" aria-selected=${tab === name} onClick=${() => onChange({ ...state, tab: name })}>${label}</button>`)}</div>
      ${tab === 'talk' && talked && html`<${Button} small label=${t('give')} onClick=${() => giving.talks()} />`}
      ${tab === 'talk' && html`<${Menu} label=${t('talk-look')} items=${lookItems({ look, onLook, threads: true })} />`}
    </div>
    ${tab === 'talk' && html`<${Talk} key=${pull.id} one=${pull} name="pull" place=${place} write=${write} onLink=${onLink} look=${look} />`}
    ${tab === 'code' && html`<${Code} key=${pull.id} host=${host} pull=${pull} viewer=${said.data.viewer.login} write=${write} reload=${reload} onLink=${onLink} look=${look} onLook=${onLook} />`}
    ${tab === 'checks' && (pull.statusCheckRollup ? html`<${Checks} host=${host} pull=${pull} actions=${html`<${Rerun} pull=${pull} place=${repository} write=${write} />`} files />` : html`<p class="empty">${t('no-checks')}</p>`)}
    ${dialog}${starting && html`<${StartNow} one=${pull} place=${place} onClose=${starting} />`}
    <//><//>
  `;
}

function Issue({ state, onChange, onLink, look, onLook, starting }) {
  const { host, repo, number: id } = state;
  const { said, problem, busy, reload } = useLoad(() => 120, 'issue', host, repo, id);
  const issue = said?.data?.repository?.issue;
  useName(issue, state, onChange);
  const place = { host, repo, number: id };
  const write = writer(place, reload);
  const { giving, dialog } = useGive({ one: issue, place, write });
  if (!issue) return problem ? html`<${Problem} problem=${problem} onRetry=${reload} />` : html`<p class="note">${t('loading')}</p>`;
  const pulls = issue.closedByPullRequestsReferences?.nodes ?? [];
  return html`
    <${Giving.Provider} value=${giving}><${Editing} key=${issue.id} id=${issue.id}>
    ${problem && html`<${Problem} problem=${problem} onRetry=${reload} />`}
    <${IssueHead} one=${issue} kind="issue" place=${place} busy=${busy} reload=${reload} write=${write} look=${lookItems({ look, onLook })}>
      <p class="muted">${by(issue)}${issue.milestone && html`・${issue.milestone.title}`} <${Labels} labels=${issue.labels} /></p>
      ${issue.assignees.nodes.length > 0 && html`<p class="muted">${t('choose-assignees-new')}: ${issue.assignees.nodes.map(({ login }) => login).join(', ')}</p>`}
      ${pulls.map((pull) => html`<p class="muted" key=${pull.url}><button type="button" tabindex="0" class="plain link" onClick=${() => onLink(pull.url)}>#${pull.number} ${pull.title}</button> ${t(`state-${stateOf(pull)}`)}</p>`)}
    <//>
    <${Talk} key=${issue.id} one=${issue} name="issue" place=${place} write=${write} onLink=${onLink} look=${look} />
    ${dialog}${starting && html`<${StartNow} one=${issue} place=${place} onClose=${starting} />`}
    <//><//>
  `;
}

/** start は、開いてすぐ、タスクを始める画面を出すか（新しいタスクの画面で、Issue などを選んだとき） */
function Main({ first, start, list: before, look: liked }) {
  const [state, setState] = useState(first);
  const [starting, setStarting] = useState(start);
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
    return html`<main class="page list-page"><${List} state=${list} onChange=${(next) => (setList(next), void keepView(next))} onOpen=${go} /><${Notices} /></main>`;
  const made = (number) => show({ view: 'issue', host: state.host, repo: state.repo, number, title: `#${number}` });
  return html`
    <main class="page">
      <div class="inner">
        <button type="button" tabindex="0" class="plain muted back" onClick=${back}><${Icon} name="back" size=${12} />${past.length && past.at(-1).view !== 'list' ? past.at(-1).title : t('back-to-list')}</button>
        <${Notices} />
        ${state.view === 'new' ? html`<${NewIssue} key=${`${state.host} ${state.repo}`} host=${state.host} repo=${state.repo} onMade=${made} />` : html`<${state.view === 'pull' ? Pull : Issue} key=${`${state.view} ${state.host} ${state.repo} ${state.number}`} state=${state} onChange=${show} onLink=${link} look=${look} onLook=${like} starting=${starting && (() => setStarting(false))} />`}
      </div>
    </main>
  `;
}

await begin(async () => {
  const [kept, list, look] = await Promise.all([plugin.load(), readView(), run('keep', 'look').then((said) => JSON.parse(said || '{}'), () => ({}))]);
  const { start, ...view } = kept ?? {};
  const first = isView(view) ? { ...view, title: typeof view.title === 'string' ? view.title : view.view === 'new' ? t('new-issue') : `#${view.number}` } : { view: 'list' };
  // 開き直したときに、もう一度始めないように
  if (start) await plugin.save(first);
  return html`<${Main} first=${first} start=${start === true && isView(view)} list=${{ kind: 'pulls', name: 'mine', ...list }} look=${look} />`;
});
