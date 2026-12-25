// 右のサイドパネル。今いるブランチの PR と CI。無ければ、PR を作る
import { useEffect, useState } from './vendor/hooks.js';
import { lightly, Notices, tell, writer } from './act.js';
import { ago, begin, browse, html, load, number, run, t, useLoad, when } from './base.js';
import { Checks } from './checks.js';
import { Compose } from './compose.js';
import { Giving, useGive } from './give.js';
import { linkItem, Links, useLinking } from './links.js';
import { Rerun, Standing, useActions } from './merge.js';
import { Button, Icon, IconButton, Menu, Problem, State } from './parts.js';
import { goesOn, paceOf, pullOf, reviewersOf, stateOf } from './pull.js';

const open = (view) => void run('open', JSON.stringify(view));
const REVIEWS = { approved: 'check', changes: 'close', commented: 'chat', asked: 'dot', dismissed: 'skip' };

function Reviewers({ pull }) {
  const people = reviewersOf(pull);
  if (!people.length) return null;
  return html`
    <section>
      <header><h2>${t('reviews')}</h2></header>
      <ul class="people">${people.map(({ name, word }) => html`<li key=${name}><span class=${`mark ${word}`}><${Icon} name=${REVIEWS[word]} size=${12} /></span><span class="name">${name}</span><span class="muted">${t(`review-${word}`)}</span></li>`)}</ul>
    </section>
  `;
}

function Pull({ here, pull, place, reload, look, onLook }) {
  const { host } = here;
  const repo = pull.repository.nameWithOwner;
  const write = writer({ host, repo }, reload);
  const { main, items, dialog } = useActions({ host, pull, place, write, look, onLook });
  const { giving, dialog: hand } = useGive({ one: pull, place: { host, repo }, mine: true, write });
  const view = { view: 'pull', host, repo, number: pull.number };
  // 違う PR が見つかったときに、外す。ブランチから見つかっただけのものも
  const dropping = linkItem({ one: pull, place: { host, repo }, linked: true, reload });
  const watching = !!here.watching?.includes(pull.number);
  const [turning, setTurning] = useState(false);
  const watch = async () => {
    setTurning(true);
    await lightly(run('watch', String(pull.number), ...(watching ? ['--off'] : [])).then((said) => tell(said)));
    await reload();
    setTurning(false);
  };
  const left = (pull.reviewThreads?.nodes ?? []).filter(({ isResolved }) => !isResolved).length;
  /** 会話の中身は、送るときに読む */
  const giveTalks = async () => {
    const { said, problem } = await load(10, 'pull', host, repo, pull.number);
    const full = said?.data?.repository?.pullRequest;
    if (full) giving.talks(null, full);
    else tell(problem?.text ?? t('problem-gone'), true);
  };
  return html`
    <${Giving.Provider} value=${giving}>
    <section class="head">
      <div class="row">
        <${State} word=${stateOf(pull)} />
        <span class="muted" title=${when(pull.updatedAt)}>#${pull.number}・${ago(pull.updatedAt)}</span>
        <span class="grow"></span>
        ${pull.state === 'OPEN' && html`<${IconButton} icon="eye" label=${watching ? t('unwatch') : t('watch')} aria-pressed=${watching} disabled=${turning} onClick=${watch} />`}
        <${IconButton} icon="link" label=${t('open-in-browser')} onClick=${() => void browse(pull.url)} />
        <${Menu} label=${t('pull-menu')} items=${[{ label: t('copy-link'), icon: 'copy', onClick: () => void run('copy', pull.url) }, dropping, ...items]} />
      </div>
      <button type="button" tabindex="0" class="plain title" onClick=${() => open(view)}>${pull.title}</button>
      <p class="muted branches"><code>${pull.baseRefName}</code> ← <code>${pull.headRefName}</code></p>
      <p class="muted">${t('changed-files', { count: pull.changedFiles })} <span class="plus">+${number(pull.additions)}</span> <span class="minus">−${number(pull.deletions)}</span>${pull.totalCommentsCount > 0 && html`・${t('comments-count', { count: pull.totalCommentsCount })}`}</p>
    </section>
    <${Standing} host=${host} pull=${pull} place=${place} write=${write} />
    ${left > 0 &&
    pull.state === 'OPEN' &&
    html`<div class="band">
      <p>${t('threads-left', { count: left })}</p>
      <p class="actions"><${Button} small label=${t('show')} onClick=${() => open(view)} /><${Button} small label=${t('give')} onClick=${giveTalks} /></p>
    </div>`}
    ${main}
    ${dialog}${hand}
    <${Checks} host=${host} pull=${pull} actions=${html`<${Rerun} pull=${pull} place=${place} write=${write} />`} />
    <${Reviewers} pull=${pull} />
    <//>
  `;
}

function Side({ look: liked }) {
  const [look, setLook] = useState(liked);
  const like = (next) => {
    setLook(next);
    void run('keep', 'look', JSON.stringify(next)).catch(() => {});
  };
  const { here, said, at, problem, busy, reload } = useLoad(({ said, here }) => paceOf(pullOf(said?.data?.repository, here)), 'side');
  const [again, setAgain] = useState(false);
  // ブランチの切り替えとコミットは、GitHub には聞かずに、短い間隔で確かめる
  useEffect(() => {
    if (!here) return;
    const timer = setInterval(async () => {
      if (!(await plugin.visible())) return;
      const { said: now } = await load(0, 'head');
      if (now && (now.branch !== here.branch || now.oid !== here.work?.oid)) await reload();
    }, 3000);
    return () => clearInterval(timer);
  }, [here?.branch, here?.work?.oid]);
  const place = said?.data?.repository;
  const pull = pullOf(place, here);
  const making = here && place && (!pull || (again && goesOn(pull, here)));
  const linking = useLinking({ here, reload });
  return html`
    <main class="side" aria-busy=${busy}>
      <div class="row tools">
        <span class="muted grow" title=${at ? when(at) : ''}>${here ? here.repo : ''}</span>
        <${IconButton} icon="reload" label=${t('reload')} disabled=${busy} onClick=${reload} />
        <${IconButton} icon="search" label=${t('open-list')} onClick=${() => open({ view: 'list' })} />
        ${here && html`<${Menu} label=${t('links-menu')} items=${[linking.item]} />`}
      </div>
      ${linking.dialog}
      ${problem && html`<${Problem} problem=${problem} onRetry=${reload} />`}
      ${!said && !problem && html`<p class="note">${t('loading')}</p>`}
      ${pull && html`<${Pull} key=${pull.id} here=${here} pull=${pull} place=${place} reload=${reload} look=${look} onLook=${like} />`}
      ${pull && !again && goesOn(pull, here) && html`<div class="band"><p>${pull.state === 'OPEN' ? t('goes-on-other') : t('goes-on')}</p><${Button} label=${t('another-pull')} onClick=${() => setAgain(true)} /></div>`}
      ${making && html`<section><header><h2>${t('new-pull')}</h2></header><${Compose} key=${here.place} here=${here} place=${place} reload=${reload} onMade=${() => setAgain(false)} /></section>`}
      ${here && html`<${Links} here=${here} shown=${pull} onOpen=${open} reload=${reload} />`}
      <${Notices} />
    </main>
  `;
}

await begin(async () => html`<${Side} look=${await run('keep', 'look').then((said) => JSON.parse(said || '{}'), () => ({}))} />`);
