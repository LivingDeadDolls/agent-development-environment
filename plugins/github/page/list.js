// PR と Issue の一覧。いくつものプロジェクトのものを、1 つの一覧に出す
import { useEffect, useRef, useState } from './vendor/hooks.js';
import { useRows, useTyping } from './act.js';
import { ago, html, keep, load, run, t, useLoad, when } from './base.js';
import { CheckCounts } from './checks.js';
import { labelColor } from './choose.js';
import { Button, Dialog, Icon, IconButton, Menu, Problem } from './parts.js';
import { stateOf } from './pull.js';
import { Projects } from './projects.js';
import { StartNow } from './start.js';

/** 用意してある絞り込み。GitHub の検索の言葉と、texts.json の「view-<名前>」 */
export const VIEWS = {
  pulls: { mine: 'is:open author:@me', asked: 'is:open review-requested:@me', open: 'is:open', involved: 'is:open involves:@me', closed: 'is:closed' },
  issues: { assigned: 'is:open assignee:@me', written: 'is:open author:@me', open: 'is:open', involved: 'is:open involves:@me', closed: 'is:closed' },
};
/** 重ねてかける絞り込み。同じ組の中では 1 つ */
export const FILTERS = {
  pulls: { drafts: { none: 'draft:false', only: 'draft:true' }, checks: { failed: 'status:failure', running: 'status:pending', passed: 'status:success' }, review: { needed: 'review:required', approved: 'review:approved', changes: 'review:changes_requested' } },
  issues: { people: { nobody: 'no:assignee' } },
};
export const SORTS = { updated: 'sort:updated-desc', created: 'sort:created-desc', oldest: 'sort:created-asc', talked: 'sort:comments-desc' };

/** 打った言葉を、ほかの条件とつないでも意味が変わらない形にする。OR を使うと、( ) で囲まないと、ほかのリポジトリのものまで出る */
function grouped(typed) {
  let words = typed.trim();
  // 閉じていない " と ( ) は、つないだ条件まで巻き込む
  if (words.split('"').length % 2 === 0) words = words.replaceAll('"', '');
  let deep = 0;
  const closed = [...words.replace(/"[^"]*"/g, '')].every((letter) => (deep += { '(': 1, ')': -1 }[letter] ?? 0) >= 0) && deep === 0;
  if (!closed) words = words.replace(/[()]/g, ' ').replace(/ +/g, ' ').trim();
  return /\b(?:OR|AND|NOT)\b/.test(words) ? `(${words})` : words;
}
/** 検索の言葉。打った言葉は、GitHub の書き方（label:bug など）もそのまま使える */
export function wordsOf({ kind, name, filters = {}, sort = 'updated', typed = '' }) {
  const chosen = Object.entries(filters).map(([group, one]) => FILTERS[kind][group]?.[one]);
  return [kind === 'pulls' ? 'is:pr' : 'is:issue', VIEWS[kind][name] ?? VIEWS[kind].open, ...chosen, grouped(typed), SORTS[sort] ?? SORTS.updated, 'archived:false'].filter(Boolean).join(' ');
}

export const Labels = ({ labels }) => (labels?.nodes ?? []).map(({ name, color }) => html`<span class="label" key=${name} style=${labelColor(color)}>${name}</span>`);

function Row({ one, onOpen, onStart }) {
  const pull = one.__typename === 'PullRequest';
  const state = stateOf(one);
  const icon = { duplicate: 'dropped', closed: pull ? 'closed' : 'done', open: pull ? 'open' : 'issue' }[state] ?? state;
  const talks = pull ? one.totalCommentsCount : one.comments.totalCount;
  const blocked = one.issueDependenciesSummary?.blockedBy;
  return html`
    <li class="entry">
      <button type="button" tabindex="0" class="item" onClick=${onOpen}>
        <span class=${`state-icon ${state}`} role="img" aria-label=${t(`state-${state}`)} title=${t(`state-${state}`)}><${Icon} name=${icon} size=${16} /></span>
        <span class="what">
          <span class="line"><b>${one.title}</b> <${Labels} labels=${one.labels} />${blocked > 0 && one.state === 'OPEN' && html`<span class="label blocked">${t('blocked', { count: blocked })}</span>`}</span>
          <span class="line muted">${one.repository.nameWithOwner} #${one.number}・${one.author?.login ?? t('nobody')}・<span title=${when(one.updatedAt)}>${ago(one.updatedAt)}</span></span>
        </span>
        <span class="facts">
          ${pull && html`<${CheckCounts} pull=${one} />`}
          ${pull && one.reviewDecision && one.state === 'OPEN' && html`<span class=${`decision ${one.reviewDecision.toLowerCase()}`}>${t(`decision-${one.reviewDecision.toLowerCase()}`)}</span>`}
          ${talks > 0 && html`<span class="count muted" title=${t('comments-count', { count: talks })}><${Icon} name="chat" size=${12} />${talks}</span>`}
        </span>
      </button>
      <${IconButton} icon="play" label=${t('start-task')} onClick=${onStart} />
    </li>
  `;
}

/** 1 つのホストの分。続きは、ここに足していく */
function Found({ host, words, repos, onOpen, onStart, onBusy, turn }) {
  const { said, problem, busy, reload } = useLoad(() => 120, 'search', host, words, '', ...repos);
  const [more, setMore] = useState([]);
  const [reading, setReading] = useState(false);
  const key = JSON.stringify([host, words, repos]);
  useEffect(() => setMore([]), [key]);
  useEffect(() => onBusy(busy), [busy]);
  const first = useRef(true);
  useEffect(() => {
    if (first.current) first.current = false;
    else void reload();
  }, [turn]);
  if (!said?.data) return problem ? html`<${Problem} problem=${problem} onRetry=${reload} />` : html`<p class="note">${t('loading')}</p>`;
  const pages = [said, ...more].map((one) => one.data.search);
  // 読んでいる間に並びが変わると、続きに同じものが入る
  const all = [...new Map(pages.flatMap(({ nodes }) => nodes).filter(({ id }) => id).map((one) => [one.id, one])).values()];
  const last = pages.at(-1).pageInfo;
  const next = async () => {
    setReading(true);
    const answer = await load(120, 'search', host, words, last.endCursor, ...repos);
    if (answer.said?.data) setMore([...more, answer.said]);
    setReading(false);
  };
  return html`
    ${problem && html`<${Problem} problem=${problem} onRetry=${reload} />`}
    ${all.length ? html`<ul class="list">${all.map((one) => html`<${Row} key=${one.id} one=${one} onOpen=${() => onOpen({ view: one.__typename === 'PullRequest' ? 'pull' : 'issue', host, repo: one.repository.nameWithOwner, number: one.number, title: `#${one.number} ${one.title}` })} onStart=${() => onStart({ one, place: { host, repo: one.repository.nameWithOwner } })} />`)}</ul>` : html`<p class="empty">${t('list-none')}</p>`}
    ${last.hasNextPage && html`<p class="more"><${Button} label=${reading ? t('loading') : t('load-more', { count: pages[0].issueCount - all.length })} disabled=${reading} onClick=${next} /></p>`}
  `;
}

/** state は { kind, name, filters, sort, typed, repos }。repos は、見るリポジトリ（「ホスト/持ち主/名前」）。空なら、全部のプロジェクト */
export function List({ state, onChange, onOpen }) {
  const [places, setPlaces] = useState(null);
  // 待っている間に、ほかの見方に替わることがある
  const now = useRef(state);
  now.current = state;
  const [typing, setTyping] = useTyping(state.typed ?? '', (typed) => onChange({ ...now.current, typed }));
  const [busy, setBusy] = useState(false);
  const [turn, setTurn] = useState(0);
  const [starting, setStarting] = useState(null);
  useEffect(() => {
    void (async () => {
      const kept = await load('kept', 'repos');
      if (kept.said) setPlaces(kept.said);
      const { said } = await load(600, 'repos');
      setPlaces(said ?? kept.said ?? []);
    })();
  }, []);
  const { kind, name, filters = {}, sort = 'updated' } = state;
  // 打ったばかりの言葉も、すぐに効かせる
  const set = (more) => onChange({ ...state, typed: typing, ...more });
  const tabs = html`
    <div class="tabs" role="tablist">
      ${['pulls', 'issues', 'projects'].map((one) => html`<button key=${one} type="button" role="tab" tabindex="0" aria-selected=${kind === one} onClick=${() => set({ kind: one, name: one === 'pulls' ? 'mine' : 'assigned', filters: {} })}>${t(`kind-${one}`)}</button>`)}
    </div>
  `;
  const all = [...new Map((places ?? []).map((one) => [`${one.host}/${one.repo}`, one])).values()];
  if (kind === 'projects') return places ? html`<${Projects} state=${state} onChange=${onChange} onOpen=${onOpen} places=${all} tabs=${tabs} />` : html`<div class="bar">${tabs}</div><p class="note">${t('loading')}</p>`;
  // 選んだ後に、プロジェクトが消えたもの
  const repos = (state.repos ?? []).filter((id) => all.some((one) => `${one.host}/${one.repo}` === id));
  const chosen = repos.length ? all.filter((one) => repos.includes(`${one.host}/${one.repo}`)) : all;
  const hosts = Object.entries(byHost(chosen));
  const words = wordsOf({ ...state, typed: state.typed });
  const make = ({ host, repo }) => onOpen({ view: 'new', host, repo, title: t('new-issue') });
  const pick = (group, one) => set({ filters: { ...filters, [group]: filters[group] === one ? undefined : one } });
  const count = Object.values(filters).filter(Boolean).length;
  return html`
    <div class="bar">
      ${tabs}
      <span class="grow"></span>
      <input type="search" value=${typing} placeholder=${t(`search-${kind}`)} aria-label=${t(`search-${kind}`)} onInput=${(event) => setTyping(event.currentTarget.value)} autocomplete="off" spellcheck=${false} />
      <${Menu}
        label=${t('repositories')}
        text=${repos.length === 1 ? repos[0].replace(/^[^/]+\//, '') : repos.length ? t('some-repositories', { count: repos.length }) : t('all-repositories')}
        items=${[
          { label: t('all-repositories'), selected: !repos.length, onClick: () => set({ repos: [] }) },
          ...all.map((one, i) => {
            const id = `${one.host}/${one.repo}`;
            return { label: one.repo, detail: one.name, lined: i === 0, selected: repos.includes(id), onClick: () => set({ repos: repos.includes(id) ? repos.filter((other) => other !== id) : [...repos, id] }) };
          }),
        ]}
      />
      <${Menu}
        label=${t('filters')}
        text=${count ? t('filters-on', { count }) : t('filters')}
        items=${[
          ...Object.entries(FILTERS[kind]).flatMap(([group, some], at) => Object.keys(some).map((one, i) => ({ label: t(`filter-${group}-${one}`), lined: at > 0 && i === 0, selected: filters[group] === one, onClick: () => pick(group, one) }))),
          ...Object.keys(SORTS).map((one, i) => ({ label: t(`sort-${one}`), lined: i === 0, selected: sort === one, onClick: () => set({ sort: one }) })),
        ]}
      />
      <${Views} state=${state} onChange=${onChange} />
      <${IconButton} icon="reload" label=${t('reload')} disabled=${busy} onClick=${() => setTurn(turn + 1)} />
      ${kind === 'issues' && chosen.length > 0 && (chosen.length === 1 ? html`<${IconButton} icon="plus" label=${t('new-issue')} onClick=${() => make(chosen[0])} />` : html`<${Menu} icon="plus" label=${t('new-issue')} items=${chosen.map((one) => ({ label: one.repo, detail: one.name, onClick: () => make(one) }))} />`)}
    </div>
    <div class="views" role="tablist">
      ${Object.keys(VIEWS[kind]).map((one) => html`<button type="button" role="tab" tabindex="0" aria-selected=${name === one} onClick=${() => set({ name: one })}>${t(`view-${one}`)}</button>`)}
    </div>
    <div class="scroll" aria-busy=${busy}>
      ${places && !all.length ? html`<p class="empty">${t('no-repositories')}</p>` : null}
      ${places && hosts.map(([host, some]) => html`<${Found} key=${host} host=${host} words=${words} repos=${some.map(({ repo }) => repo)} turn=${turn} onBusy=${setBusy} onOpen=${onOpen} onStart=${setStarting} />`)}
      ${!places && html`<p class="note">${t('loading')}</p>`}
    </div>
    ${starting && html`<${StartNow} key=${starting.one.id} ...${starting} onClose=${() => setStarting(null)} />`}
  `;
}

/** 名前を付けて覚えた見方。[{ id, name, state }]。id は、名前と同じ */
function Views({ state, onChange }) {
  const [views, setView] = useRows('views');
  const [naming, setNaming] = useState(null);
  const same = ({ state: other }) => wordsOf(other) === wordsOf(state) && String(other.repos ?? []) === String(state.repos ?? []);
  const now = views.find(same);
  const save = async () => setView(naming.trim(), { id: naming.trim(), name: naming.trim(), state });
  return html`
    <${Menu}
      label=${t('saved-views')}
      icon="bookmark"
      items=${[...views.map((one) => ({ label: one.name, selected: one === now, onClick: () => onChange(one.state) })), now ? { label: t('drop-view', { name: now.name }), lined: true, onClick: () => setView(now.id, null) } : { label: t('save-view'), lined: views.length > 0, onClick: () => setNaming('') }]}
    />
    ${naming !== null && html`<${Dialog} title=${t('save-view-title')} submit=${t('save')} disabled=${!naming.trim()} run=${save} onClose=${() => setNaming(null)}><label>${t('view-name')}<input value=${naming} onInput=${(event) => setNaming(event.currentTarget.value)} autocomplete="off" spellcheck=${false} /></label><//>`}
  `;
}

/** Object.groupBy は、macOS 14.3 までの WebKit に無い */
function byHost(all) {
  const found = {};
  for (const one of all) (found[one.host] ??= []).push(one);
  return found;
}

/** 前に見ていた見方を読む・覚える。プロジェクトごと */
export const readView = async () => JSON.parse((await run('keep', 'project:list').catch(() => '')) || 'null');
export const keepView = (state) => keep('project:list', state).catch(() => {});
