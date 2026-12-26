// 右のサイドパネル。今いるブランチのコミット・プッシュ・PR の作成と、その PR の CI
import { useEffect, useRef, useState } from './vendor/hooks.js';
import { ago, begin, browse, html, load, number, run, t, useLoad, when } from './base.js';
import { Checks } from './checks.js';
import { Compose, readKept } from './compose.js';
import { Area, Button, Icon, IconButton, Loading, Menu, Problem, State } from './parts.js';
import { mergeOf, paceOf, pullOf, reviewersOf, stateOf, stopOf } from './pull.js';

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

/** 今のタスクに紐付けた Issue。押すとタブで開く */
function Links({ links, reload }) {
  if (!links.length) return null;
  const unlink = async ({ host, repo, number }) => {
    await run('issues', 'unlink', `https://${host}/${repo}/issues/${number}`);
    await reload();
  };
  return html`
    <section>
      <header><h2>${t('links')}</h2></header>
      <ul class="checks">
        ${links.map(
          (one) => html`
            <li key=${`${one.host}/${one.repo}#${one.number}`}>
              <div class="row">
                <button type="button" tabindex="0" class="plain grow" onClick=${() => open({ view: 'issue', host: one.host, repo: one.repo, number: one.number })}>
                  <${Icon} name="issue" size=${14} /><span class="name">${one.title}</span><span class="muted">#${one.number}</span>
                </button>
                <${IconButton} icon="close" size=${12} label=${t('unlink')} onClick=${() => void unlink(one)} />
              </div>
            </li>
          `,
        )}
      </ul>
    </section>
  `;
}

const Branches = ({ base, head }) => html`<p class="muted branches">${base && html`<code>${base}</code> ← `}<code>${head}</code></p>`;

function Pull({ host, pull }) {
  const merge = mergeOf(pull);
  const view = { view: 'pull', host, repo: pull.repository.nameWithOwner, number: pull.number };
  return html`
    <section class="head">
      <div class="row">
        <${State} word=${stateOf(pull)} />
        <span class="muted" title=${when(pull.updatedAt)}>#${pull.number}・${ago(pull.updatedAt)}</span>
        <span class="grow"></span>
        <${IconButton} icon="link" label=${t('open-in-browser')} onClick=${() => void browse(pull.url)} />
        <${Menu} label=${t('pull-menu')} items=${[{ label: t('copy-link'), icon: 'copy', onClick: () => void run('copy', pull.url) }]} />
      </div>
      <button type="button" tabindex="0" class="plain title" onClick=${() => open(view)}>${pull.title}</button>
      <p class="muted">${t('changed-files', { count: pull.changedFiles })} <span class="plus">+${number(pull.additions)}</span> <span class="minus">−${number(pull.deletions)}</span>${pull.totalCommentsCount > 0 && html`・${t('comments-count', { count: pull.totalCommentsCount })}`}</p>
    </section>
    ${merge && html`<p class=${`band ${merge.tone}`}>${t(`merge-${merge.word}`, { base: pull.baseRefName })}</p>`}
    <${Checks} host=${host} pull=${pull} />
    <${Reviewers} pull=${pull} />
  `;
}

/** コミットメッセージの欄。書きかけは、閉じても、ボタンの並び（Acts）が覚えている */
function CommitForm({ tree, message, onMessage, busy, onCommit, onClose }) {
  const card = useRef(null);
  useEffect(() => card.current.querySelector('textarea').focus(), []);
  const ready = !busy && !tree.conflicted && tree.changed > 0 && !!message.trim();
  const press = (event) => {
    if (event.key !== 'Enter' || !event.metaKey || event.isComposing) return;
    event.preventDefault();
    if (ready) onCommit();
  };
  return html`
    <div ref=${card} class="compose card">
      <${Area} value=${message} onInput=${onMessage} onKeyDown=${press} disabled=${busy} rows="3" aria-label=${t('commit-message')} placeholder=${t('commit-message')} />
      <p class="note">${tree.staged ? t('will-commit-staged', { count: tree.staged }) : t('will-commit-all', { count: tree.changed })}</p>
      <footer><${Button} label=${t('cancel')} disabled=${busy} onClick=${onClose} /><${Button} primary busy=${busy} label=${busy ? t('committing') : t('commit')} disabled=${!ready} onClick=${onCommit} /></footer>
    </div>
  `;
}

/** コミットから PR の作成までの、4 つのボタン。押せないものは、乗せると理由が出る */
function Acts({ here, place, pull, reload }) {
  /** 開いている欄。commit・push・draft・pull のどれか */
  const [form, setForm] = useState(null);
  const [message, setMessage] = useState('');
  const [busy, setBusy] = useState(null);
  const [error, setError] = useState('');
  /** 手元の変更。ファイルを直しただけでも変わるので、GitHub には聞かずに確かめる */
  const [tree, setTree] = useState(here.work.tree);
  useEffect(() => setTree(here.work.tree), [here]);
  /** エージェントが渡した下書きのうち、最後に開いたもの（閉じたら、もう勝手に開かない）と、開いてよいか */
  const seen = useRef(0);
  const waits = useRef(false);

  useEffect(() => {
    let live = true;
    const look = async () => {
      if (!waits.current || !(await plugin.visible())) return;
      const given = await readKept(`handed-${here.place}`);
      if (!live || !waits.current || !(given?.at > seen.current)) return;
      seen.current = given.at;
      setForm(given.draft ? 'draft' : 'pull');
    };
    void look();
    const timer = setInterval(look, 3000);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [here.place]);

  useEffect(() => {
    const timer = setInterval(async () => {
      if (!(await plugin.visible())) return;
      const { said: now } = await load(0, 'head', here.to, here.head);
      if (!now) return;
      if (now.branch !== here.branch || now.oid !== here.work.oid || now.sent !== here.work.sent || now.confirm !== here.confirm) await reload();
      else setTree(now.tree);
    }, 3000);
    return () => clearInterval(timer);
  }, [here]);

  const now = { ...here, work: { ...here.work, tree } };
  const { work } = now;
  const natural = work.base || place?.defaultBranchRef?.name || '';
  const stops = { commit: stopOf('commit', now, place, pull), push: stopOf('push', now, place, pull), pull: stopOf('pull', now, place, pull) };
  stops.draft = stops.pull;
  // マージ先を決めた下書きなら、ほかの理由（既定のブランチにいるなど）では止めない
  waits.current = form === null && !['no-place', 'has-pull', 'no-new-commits'].includes(stops.pull);
  const unsent = work.unsent ?? work.count;

  const write = async (act, more) => {
    setBusy(act);
    setError('');
    try {
      const { host, repo, from, to, head } = here;
      await run('write', JSON.stringify({ act, host, repo, from, to, head, oid: work.oid, ...more }));
      if (act === 'commit') setMessage('');
      setForm((now) => (now === act ? null : now));
    } catch (e) {
      setError(e.message);
    }
    // できなかったのは、手元かリモートが変わったためのことが多い。どちらでも、今の様子を出す
    await reload();
    setBusy(null);
  };
  const toggle = (name) => {
    setError('');
    setForm(form === name ? null : name);
  };
  const act = (name, label, more) => html`<${Button} busy=${name === 'push' && busy === 'push'} label=${label} title=${stops[name] ? t(`stop-${stops[name]}`, { base: natural }) : undefined} disabled=${!!busy || (!!stops[name] && form !== name)} ...${more ?? { 'aria-expanded': form === name, onClick: () => toggle(name) }} />`;
  const facts = [
    tree.changed > 0 && t('count-changed', { count: tree.changed }),
    here.branch && unsent > 0 && t('count-unsent', { count: unsent }),
    work.behind > 0 && t('count-behind', { count: work.behind }),
  ].filter(Boolean);
  const target = { remote: here.to, repo: here.from, head: here.head };
  const goes = unsent == null ? t('push-some-to', target) : t('push-to', { count: unsent, ...target });
  return html`
    <section class="head">
      <${Branches} base=${pull?.state === 'OPEN' ? pull.baseRefName : here.branch !== natural && natural} head=${here.branch || (work.oid ?? '').slice(0, 7)} />
      <div class="four">
        ${act('commit', t('commit'))}
        ${act('push', busy === 'push' ? t('pushing') : t('push'), here.confirm ? undefined : { onClick: () => void write('push'), ...(stops.push ? {} : { title: goes }) })}
        ${act('draft', t('draft-pull'))}
        ${act('pull', t('pull'))}
      </div>
      ${facts.length > 0 && html`<p class="note">${facts.join(t('and'))}</p>`}
      ${error && html`<p class="error" role="alert">${error}</p>`}
    </section>
    ${form === 'commit' && html`<${CommitForm} tree=${tree} message=${message} onMessage=${setMessage} busy=${!!busy} onCommit=${() => void write('commit', { message, seen: tree.seen })} onClose=${() => setForm(null)} />`}
    ${form === 'push' && html`
      <div class="compose card">
        <p class="note">${stops.push ? t(`stop-${stops.push}`) : goes}</p>
        <footer><${Button} label=${t('cancel')} disabled=${!!busy} onClick=${() => setForm(null)} /><${Button} primary busy=${!!busy} label=${busy ? t('pushing') : t('push')} disabled=${!!busy || !!stops.push} onClick=${() => void write('push')} /></footer>
      </div>
    `}
    ${(form === 'draft' || form === 'pull') && place && html`<${Compose} asDraft=${form === 'draft'} here=${now} place=${place} reload=${reload} onClose=${() => setForm(null)} />`}
  `;
}

function Side() {
  const { here, said, at, problem, busy, reload } = useLoad(({ said, here }) => paceOf(pullOf(said?.data?.repository, here)), 'side');
  const place = said?.data?.repository;
  const pull = pullOf(place, here);
  return html`
    <main class="side" aria-busy=${busy}>
      <div class="row tools">
        <span class="muted grow" title=${at ? when(at) : ''}>${here ? here.repo : ''}</span>
        <${IconButton} icon="reload" label=${t('reload')} disabled=${busy} onClick=${reload} />
        <${IconButton} icon="search" label=${t('open-list')} onClick=${() => open({ view: 'list' })} />
      </div>
      ${problem && html`<${Problem} problem=${problem} onRetry=${reload} />`}
      ${!said && !problem && html`<${Loading} />`}
      ${here?.work && html`<${Acts} key=${here.place} here=${here} place=${place} pull=${pull} reload=${reload} />`}
      ${here?.links && html`<${Links} links=${here.links} reload=${reload} />`}
      ${pull && html`<${Pull} key=${pull.id} host=${here.host} pull=${pull} />`}
    </main>
  `;
}

await begin(() => html`<${Side} />`);
