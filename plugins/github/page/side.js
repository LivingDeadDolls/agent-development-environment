// 右のサイドパネル。今いるブランチの PR と CI。無ければ、PR を作る
import { useEffect, useState } from './vendor/hooks.js';
import { Notices, writer } from './act.js';
import { ago, begin, browse, html, load, number, run, t, useLoad, when } from './base.js';
import { Checks } from './checks.js';
import { Compose } from './compose.js';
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

function Pull({ host, pull, place, reload, look, onLook }) {
  const write = writer({ host, repo: pull.repository.nameWithOwner }, reload);
  const { main, items, dialog } = useActions({ host, pull, place, write, look, onLook });
  const view = { view: 'pull', host, repo: pull.repository.nameWithOwner, number: pull.number };
  return html`
    <section class="head">
      <div class="row">
        <${State} word=${stateOf(pull)} />
        <span class="muted" title=${when(pull.updatedAt)}>#${pull.number}・${ago(pull.updatedAt)}</span>
        <span class="grow"></span>
        <${IconButton} icon="link" label=${t('open-in-browser')} onClick=${() => void browse(pull.url)} />
        <${Menu} label=${t('pull-menu')} items=${[{ label: t('copy-link'), icon: 'copy', onClick: () => void run('copy', pull.url) }, ...items]} />
      </div>
      <button type="button" tabindex="0" class="plain title" onClick=${() => open(view)}>${pull.title}</button>
      <p class="muted branches"><code>${pull.baseRefName}</code> ← <code>${pull.headRefName}</code></p>
      <p class="muted">${t('changed-files', { count: pull.changedFiles })} <span class="plus">+${number(pull.additions)}</span> <span class="minus">−${number(pull.deletions)}</span>${pull.totalCommentsCount > 0 && html`・${t('comments-count', { count: pull.totalCommentsCount })}`}</p>
    </section>
    <${Standing} host=${host} pull=${pull} place=${place} write=${write} />
    ${main}
    ${dialog}
    <${Checks} host=${host} pull=${pull} actions=${html`<${Rerun} pull=${pull} place=${place} write=${write} />`} />
    <${Reviewers} pull=${pull} />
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
  return html`
    <main class="side" aria-busy=${busy}>
      <div class="row tools">
        <span class="muted grow" title=${at ? when(at) : ''}>${here ? here.repo : ''}</span>
        <${IconButton} icon="reload" label=${t('reload')} disabled=${busy} onClick=${reload} />
        <${IconButton} icon="search" label=${t('open-list')} onClick=${() => open({ view: 'list' })} />
      </div>
      ${problem && html`<${Problem} problem=${problem} onRetry=${reload} />`}
      ${!said && !problem && html`<p class="note">${t('loading')}</p>`}
      ${pull && html`<${Pull} key=${pull.id} host=${here.host} pull=${pull} place=${place} reload=${reload} look=${look} onLook=${like} />`}
      ${pull && !again && goesOn(pull, here) && html`<div class="band"><p>${t('goes-on', { count: here.work.count })}</p><${Button} label=${t('another-pull')} onClick=${() => setAgain(true)} /></div>`}
      ${making && html`<section><header><h2>${t('new-pull')}</h2></header><${Compose} key=${here.place} here=${here} place=${place} reload=${reload} onMade=${() => setAgain(false)} /></section>`}
      <${Notices} />
    </main>
  `;
}

await begin(async () => html`<${Side} look=${await run('keep', 'look').then((said) => JSON.parse(said || '{}'), () => ({}))} />`);
