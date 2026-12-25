// タスクにつながっている PR と Issue。つなぐ・外す。GitHub には何も書かない
import { useEffect, useState } from './vendor/hooks.js';
import { lightly, tell } from './act.js';
import { html, run, t, useLoad } from './base.js';
import { Dialog, Icon, IconButton } from './parts.js';
import { stateOf } from './pull.js';

const urlOf = ({ view, host, repo, number }) => `https://${host}/${repo}/${view === 'pull' ? 'pull' : 'issues'}/${number}`;
/** タスクにつないであるか。links は、load.pl が返す、そのタスクのつながり */
export const isLinked = ({ number }, { host, repo }, links) => links.some((one) => !one.off && one.number === number && one.host === host && one.repo.toLowerCase() === repo.toLowerCase());
/** 今のタスクにつなぐ。word は、番号か URL */
const link = (word) => run('link', word);
/** 外す。PR は、ブランチから見つかっても、もう出ない */
const unlink = (one) => run('link', urlOf(one), '--remove');

/** 番号か URL か、題の言葉で探して選ぶ */
function Choose({ here, reload, onClose }) {
  const [typed, setTyped] = useState('');
  const [words, setWords] = useState('');
  const ready = /^\s*(#?\d+|https:\/\/\S+)\s*$/.test(typed);
  useEffect(() => {
    // 選んだ後の番号では、探し直さない
    if (ready) return;
    const timer = setTimeout(() => setWords(typed.trim()), 300);
    return () => clearTimeout(timer);
  }, [typed]);
  const { said } = useLoad(() => 60, 'complete', here.host, here.repo, '#', words);
  const found = (said?.data?.issues?.nodes ?? []).filter(({ number }) => number);
  const send = async () => {
    await link(typed.trim());
    await reload();
  };
  return html`
    <${Dialog} title=${t('link-title')} submit=${t('link-submit')} disabled=${!ready} run=${send} onClose=${onClose}>
      <div class="pick">
        <input type="search" value=${typed} placeholder=${t('link-hint')} aria-label=${t('link-hint')} onInput=${(event) => setTyped(event.currentTarget.value)} autocomplete="off" spellcheck=${false} />
        <ul>${found.map(({ number, title }) => html`<li key=${number}><button type="button" tabindex="0" class="plain" aria-current=${typed === `#${number}` ? 'true' : undefined} onClick=${() => setTyped(`#${number}`)}><span class="muted">#${number}</span> ${title}</button></li>`)}</ul>
      </div>
      <p class="note">${t('link-detail')}</p>
    <//>
  `;
}

/** つなぐ操作。{ item: メニューの行, dialog } */
export function useLinking({ here, reload }) {
  const [asking, setAsking] = useState(false);
  return {
    item: { label: t('link-other'), icon: 'link', onClick: () => setAsking(true) },
    dialog: asking && html`<${Choose} here=${here} reload=${reload} onClose=${() => setAsking(false)} />`,
  };
}

/** 開いている PR か Issue を、今のタスクにつなぐ・外す、メニューの行 */
export function linkItem({ one, place, linked, reload }) {
  const now = { view: one.__typename === 'PullRequest' ? 'pull' : 'issue', host: place.host, repo: place.repo, number: one.number };
  const act = async () => {
    await (linked ? unlink(now) : link(urlOf(now)));
    tell(linked ? t('unlinked', { number: one.number }) : t('linked', { number: one.number }));
    await reload();
  };
  return { label: linked ? t('unlink-here') : t('link-here'), icon: 'link', onClick: () => void lightly(act()) };
}

/** つながっているもの。PR のうち、上に大きく出しているもの（shown）は除く */
export function Links({ here, shown, onOpen, reload }) {
  const rows = here.links.filter((one) => !one.off && !(shown && one.view === 'pull' && isLinked(shown, { host: here.host, repo: shown.repository.nameWithOwner }, [one])));
  return rows.length > 0 && html`<${Rows} rows=${rows} here=${here} onOpen=${onOpen} reload=${reload} />`;
}

function Rows({ rows, here, onOpen, reload }) {
  // 1 回に聞けるのは、1 つのホスト。別のホストのものは、覚えてある題だけを出す
  const { said: now } = useLoad(() => 300, 'linked', here.host, ...rows.filter(({ host }) => host === here.host).map(({ repo, number }) => `${repo}#${number}`));
  const drop = async (one) => {
    await unlink(one);
    await reload();
  };
  return html`
    <section>
      <header><h2>${t('links')}</h2></header>
      <ul class="checks">
        ${rows.map((one) => {
          const known = now?.[`${one.repo}#${one.number}`];
          const state = known ? stateOf(known) : 'open';
          const icon = { duplicate: 'dropped', closed: one.view === 'pull' ? 'closed' : 'done', open: one.view === 'pull' ? 'open' : 'issue' }[state] ?? state;
          return html`
            <li key=${urlOf(one)}>
              <div class="row">
                <button type="button" tabindex="0" class="plain grow" onClick=${() => onOpen({ view: one.view, host: one.host, repo: one.repo, number: one.number })}>
                  <span class=${`state-icon ${state}`} role="img" aria-label=${known ? t(`state-${state}`) : ''} title=${known ? t(`state-${state}`) : ''}><${Icon} name=${icon} size=${14} /></span>
                  <span class="name">${known?.title ?? one.title}</span>
                  <span class="muted">#${one.number}</span>
                </button>
                <${IconButton} icon="close" size=${12} label=${t('unlink-this', { number: one.number })} onClick=${() => void lightly(drop(one))} />
              </div>
            </li>
          `;
        })}
      </ul>
    </section>
  `;
}
