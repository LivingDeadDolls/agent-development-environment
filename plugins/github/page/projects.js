// GitHub Projects を、GitHub で作った見方（板・表・時間の表）で見る。板では、カードを動かすと状態が変わる
import { useEffect, useMemo, useRef, useState } from './vendor/hooks.js';
import { lightly, tell, useTyping, writer } from './act.js';
import { browse, dayOf, html, run, t, useLoad } from './base.js';
import { choicesIn, daysFrom, groupsOf, scaleOf, sorted, spanOf, valueOf, viewIn } from './board.js';
import { labelColor } from './choose.js';
import { Button, Icon, IconButton, Menu, Problem } from './parts.js';
import { stateOf } from './pull.js';
import { StartNow } from './start.js';

/** GitHub の色の名前 → アプリの色 */
const COLORS = { RED: 'var(--err)', ORANGE: 'var(--warn)', YELLOW: 'var(--warn)', GREEN: 'var(--done)', BLUE: 'var(--focus)', PURPLE: 'var(--accent)', PINK: 'var(--err)', GRAY: 'var(--muted)' };
const dot = (color) => html`<span class="dot" style=${`background: ${COLORS[color] ?? COLORS.GRAY}`}></span>`;

const linkTo = (one, host) => ({ view: one.__typename === 'PullRequest' ? 'pull' : 'issue', host, repo: one.repository.nameWithOwner, number: one.number, title: `#${one.number} ${one.title}` });
/** PR・Issue・下書きの印。見る権限の無いものは、中身が無い */
function Sign({ one }) {
  if (!one?.number) return html`<span class="state-icon draft"><${Icon} name="edit" size=${14} /></span>`;
  const state = stateOf(one);
  const pull = one.__typename === 'PullRequest';
  const icon = { duplicate: 'dropped', closed: pull ? 'closed' : 'done', open: pull ? 'open' : 'issue' }[state] ?? state;
  return html`<span class=${`state-icon ${state}`} role="img" aria-label=${t(`state-${state}`)}><${Icon} name=${icon} size=${14} /></span>`;
}

/** カード 1 枚。動かせるなら、つかんで運べる。キーボードでは、メニューから同じことができる */
function Card({ card, host, onOpen, menu, onGrab }) {
  const one = card.content;
  return html`
    <li class="card" data-card=${card.id} onPointerDown=${(event) => onGrab?.(event, card)}>
      <div class="row">
        <${Sign} one=${one} />
        <span class="muted grow">${one?.number ? `${one.repository.nameWithOwner.split('/')[1]} #${one.number}` : t('draft-card')}</span>
        <${Menu} label=${t('card-menu')} items=${menu(card)} />
      </div>
      ${one?.number ? html`<button type="button" tabindex="0" class="plain" onClick=${() => onOpen(linkTo(one, host))}>${one.title}</button>` : html`<span>${one?.title ?? t('hidden-card')}</span>`}
      ${(one?.labels?.nodes.length > 0 || one?.assignees?.nodes.length > 0) && html`<div class="facts">${one.labels.nodes.map(({ id, name, color }) => html`<span class="label" key=${id} style=${labelColor(color)}>${name}</span>`)}<span class="muted">${one.assignees.nodes.map(({ login }) => login).join('、')}</span></div>`}
    </li>
  `;
}

/** カードを運ぶ。離した列が前と違えば onDrop。HTML の drag and drop は、アプリ（Tauri）がファイルのために使っているので、使わない */
function useDrag(onDrop) {
  const [over, setOver] = useState(null);
  const grab = (event, card) => {
    if (event.button !== 0 || event.target.closest('button')) return;
    const box = event.currentTarget;
    const [x, y] = [event.clientX, event.clientY];
    const home = box.closest('[data-column]').dataset.column;
    let moving = false;
    const columnAt = ({ clientX, clientY }) => document.elementFromPoint(clientX, clientY)?.closest('[data-column]')?.dataset.column ?? null;
    const move = (now) => {
      if (!moving && Math.hypot(now.clientX - x, now.clientY - y) < 5) return;
      moving = true;
      box.classList.add('moving');
      box.style.translate = `${now.clientX - x}px ${now.clientY - y}px`;
      setOver(columnAt(now));
    };
    const stop = (now) => {
      for (const [name, act] of Object.entries(acts)) removeEventListener(name, act, true);
      const to = moving && now.type === 'pointerup' ? columnAt(now) : null;
      box.classList.remove('moving');
      box.style.translate = '';
      setOver(null);
      if (to !== null && to !== home) onDrop(card, to);
    };
    const cancel = (now) => now.key === 'Escape' && stop(now);
    const acts = { pointermove: move, pointerup: stop, pointercancel: stop, keydown: cancel };
    for (const [name, act] of Object.entries(acts)) addEventListener(name, act, true);
  };
  return { over, grab };
}

function Board({ cards, view, host, onOpen, menu, onMove, can }) {
  const { over, grab } = useDrag((card, to) => onMove(card, to === '' ? null : to));
  return html`
    <div class="board">
      ${groupsOf(cards, view.columns).map(
        ({ key, name, color, cards }) => html`
          <section key=${key ?? ''} data-column=${key ?? ''} class=${over === (key ?? '') ? 'over' : ''}>
            <header>${dot(color)}<h2>${name ?? t('no-value', { field: view.columns.name })}</h2><span class="muted">${cards.length}</span></header>
            <ul>${cards.map((card) => html`<${Card} key=${card.id} card=${card} host=${host} onOpen=${onOpen} menu=${menu} onGrab=${can && grab} />`)}</ul>
          </section>
        `,
      )}
    </div>
  `;
}

function Table({ cards, view, host, onOpen, menu }) {
  const cell = (card, field) => {
    const one = card.content;
    if (field.dataType === 'TITLE') return html`<${Sign} one=${one} /> ${one?.number ? html`<button type="button" tabindex="0" class="plain" onClick=${() => onOpen(linkTo(one, host))}>${one.title}</button> <span class="muted">#${one.number}</span>` : (one?.title ?? t('hidden-card'))}`;
    if (field.dataType === 'LABELS') return (one?.labels?.nodes ?? []).map(({ id, name, color }) => html`<span class="label" key=${id} style=${labelColor(color)}>${name}</span>`);
    const value = valueOf(card, field);
    const choice = value && choicesIn(field).find(({ key }) => key === value.key);
    return value && html`${choice && dot(choice.color)}${value.text}`;
  };
  const rows = (some) => some.map((card) => html`<tr key=${card.id}>${view.fields.map((field) => html`<td key=${field.id}>${cell(card, field)}</td>`)}<td class="tail"><${Menu} label=${t('card-menu')} items=${menu(card)} /></td></tr>`);
  return html`
    <div class="sheet">
      <table>
        <thead><tr>${view.fields.map(({ id, name }) => html`<th key=${id}>${name}</th>`)}<th></th></tr></thead>
        ${view.group
          ? groupsOf(cards, view.group, { empty: false }).map(({ key, name, color, cards }) => html`<tbody key=${key ?? ''}><tr class="group"><th colspan=${view.fields.length + 1}>${dot(color)}${name ?? t('no-value', { field: view.group.name })} <span class="muted">${cards.length}</span></th></tr>${rows(cards)}</tbody>`)
          : html`<tbody>${rows(cards)}</tbody>`}
      </table>
    </div>
  `;
}

/** 1 日の幅（px） */
const DAY = 9;
function Roadmap({ cards, view, host, onOpen }) {
  const today = new Date().toLocaleDateString('sv');
  const placed = cards.map((card) => ({ card, span: spanOf(card, view.dates) }));
  const { from, days, months } = scaleOf(placed.flatMap(({ span }) => span ?? []), today);
  const pane = useRef(null);
  const now = daysFrom(from, today);
  // 初めは、今日が見える所から
  useEffect(() => void (pane.current && (pane.current.scrollLeft = Math.max(0, now * DAY - 200))), [from]);
  if (!view.dates.length) return html`<p class="empty">${t('no-dates')}</p>`;
  return html`
    <div class="roadmap" ref=${pane} style=${`--day: ${DAY}px; --days: ${days}`}>
      <div class="months">${months.map(({ at, day }) => html`<span key=${day} style=${`--at: ${at}`}>${dayOf(day, { year: 'numeric', month: 'short' })}</span>`)}<i style=${`--at: ${now}`} title=${dayOf(today)}></i></div>
      <ul>
        ${placed.map(
          ({ card, span }) => html`
            <li key=${card.id}>
              <div class="name"><${Sign} one=${card.content} />${card.content?.number ? html`<button type="button" tabindex="0" class="plain" title=${card.content.title} onClick=${() => onOpen(linkTo(card.content, host))}>${card.content.title}</button>` : html`<span>${card.content?.title ?? t('hidden-card')}</span>`}</div>
              ${span && html`<span class="span" style=${`--at: ${daysFrom(from, span.start)}; --long: ${daysFrom(span.start, span.end) + 1}`} title=${span.start === span.end ? dayOf(span.start) : `${dayOf(span.start)}〜${dayOf(span.end)}`}></span>`}
            </li>
          `,
        )}
      </ul>
    </div>
  `;
}
const LAYOUTS = { BOARD_LAYOUT: Board, TABLE_LAYOUT: Table, ROADMAP_LAYOUT: Roadmap };

/** 開いた 1 つ。state は { project: { host, id, title }, view, typed } */
function Project({ state, onChange, onOpen, turn, onBusy }) {
  const { host, id } = state.project;
  const about = useLoad(() => 600, 'project', host, id);
  const project = about.said?.data?.node;
  const view = useMemo(() => project && viewIn(project, state.view), [project, state.view]);
  const words = [view?.filter, state.typed].filter(Boolean).join(' ');
  return html`
    ${about.problem && html`<${Problem} problem=${about.problem} onRetry=${about.reload} />`}
    ${!project && !about.problem && html`<p class="note">${t('loading')}</p>`}
    ${project && html`<div class="views" role="tablist">${project.views.nodes.map((one) => html`<button key=${one.id} type="button" role="tab" tabindex="0" aria-selected=${one.id === view.id} onClick=${() => onChange({ ...state, view: one.id })}>${one.name}</button>`)}</div><${Cards} key=${id} host=${host} project=${project} view=${view} words=${words} onOpen=${onOpen} turn=${turn} onBusy=${onBusy} />`}
  `;
}

function Cards({ host, project, view, words, onOpen, turn, onBusy }) {
  const { said, problem, busy, reload } = useLoad(() => 120, 'cards', host, project.id, words);
  /** 動かしたばかりで、まだ返事に入っていないもの（カード → 列） */
  const [moved, setMoved] = useState({});
  /** 書き込みの順番（カード → 終わるまで） */
  const turns = useRef({});
  const [starting, setStarting] = useState(null);
  useEffect(() => onBusy(busy), [busy]);
  useEffect(() => void (turn && reload()), [turn]);
  const pages = said?.map(({ data }) => data.node.items) ?? [];
  const cards = useMemo(() => {
    const field = view.columns;
    const all = pages.flatMap(({ nodes }) => nodes).map((card) => {
      if (!(card.id in moved)) return card;
      const rest = card.fieldValues.nodes.filter((one) => one.field?.id !== field.id);
      const choice = choicesIn(field).find(({ key }) => key === moved[card.id]);
      return { ...card, fieldValues: { nodes: choice ? [...rest, { field, name: choice.name, title: choice.name, ...(field.options ? { optionId: choice.key } : { iterationId: choice.key, startDate: '2000-01-01', duration: 1 }) }] : rest } };
    });
    return sorted(all, view.sorts);
  }, [said, view, moved]);
  if (!said) return problem ? html`<${Problem} problem=${problem} onRetry=${reload} />` : html`<p class="note">${t('loading')}</p>`;
  const can = project.viewerCanUpdate && !!view.columns;
  const move = async (card, key) => {
    const field = view.columns;
    setMoved((before) => ({ ...before, [card.id]: key }));
    const name = choicesIn(field).find((one) => one.key === key)?.name ?? t('no-value', { field: field.name });
    const value = key === null ? null : field.options ? { singleSelectOptionId: key } : { iterationId: key };
    const send = () => lightly(writer({ host, repo: '' }, reload)('card', { project: project.id, id: card.id, field: field.id, value }).then(() => tell(t('card-moved', { title: card.content?.title ?? '', name, project: project.title }))));
    // 同時に送ると、先に運んだほうが、後から届くことがある
    const mine = (turns.current[card.id] = (turns.current[card.id] ?? Promise.resolve()).then(send));
    await mine;
    // うまくいけば返事に入っていて、だめなら元の列に戻る。続けて運んでいれば、その終わりを待つ
    if (turns.current[card.id] === mine) setMoved(({ [card.id]: _, ...rest }) => rest);
  };
  const menu = (card) => {
    const one = card.content;
    const now = valueOf(card, view.columns)?.key ?? null;
    return [
      one?.number && { label: t('start-task'), icon: 'play', onClick: () => setStarting({ one, place: { host, repo: one.repository.nameWithOwner } }) },
      one?.url && { label: t('open-in-browser'), icon: 'link', onClick: () => void browse(one.url) },
      one?.url && { label: t('copy-link'), icon: 'copy', onClick: () => void run('copy', one.url) },
      ...(can ? [...choicesIn(view.columns), { key: null, name: t('no-value', { field: view.columns.name }) }].map(({ key, name }, i) => ({ label: name, lined: i === 0 && !!one?.number, selected: key === now, onClick: () => key !== now && void move(card, key) })) : []),
    ];
  };
  const Shown = LAYOUTS[view.layout] ?? Table;
  const total = pages[0]?.totalCount ?? 0;
  return html`
    ${problem && html`<${Problem} problem=${problem} onRetry=${reload} />`}
    <div class="scroll" aria-busy=${busy}>
      ${cards.length ? html`<${Shown} cards=${cards} view=${view} host=${host} onOpen=${onOpen} menu=${menu} onMove=${move} can=${can} />` : html`<p class="empty">${t('list-none')}</p>`}
      ${total > cards.length && html`<p class="note">${t('cards-cut', { count: total, shown: cards.length })}</p>`}
    </div>
    ${starting && html`<${StartNow} key=${starting.one.id} ...${starting} onClose=${() => setStarting(null)} />`}
  `;
}

/** 選ぶ所と、開いたもの。places は、プロジェクトのリポジトリ。tabs は、PR・Issue との切り替え */
export function Projects({ state, onChange, onOpen, places, tabs }) {
  const [turn, setTurn] = useState(0);
  const [busy, setBusy] = useState(false);
  const now = useRef(state);
  now.current = state;
  const [typing, setTyping] = useTyping(state.typed ?? '', (typed) => onChange({ ...now.current, typed }));
  const owners = [...new Set(places.map(({ host, repo }) => `${host}/${repo.split('/')[0]}`))].sort();
  const { said, problem, reload } = useLoad(() => 600, 'projects', ...owners);
  const all = said ?? [];
  const { project } = state;
  return html`
    <div class="bar">
      ${tabs}
      <span class="grow"></span>
      <input type="search" value=${typing} placeholder=${t('search-projects')} aria-label=${t('search-projects')} onInput=${(event) => setTyping(event.currentTarget.value)} autocomplete="off" spellcheck=${false} />
      <${Menu} label=${t('kind-projects')} text=${project?.title ?? t('choose-project')} items=${all.map((one) => ({ label: one.title, detail: one.owner, selected: one.id === project?.id, onClick: () => onChange({ ...state, project: { host: one.host, id: one.id, title: one.title, url: one.url }, view: null }) }))} />
      ${project && html`<${IconButton} icon="link" label=${t('open-in-browser')} onClick=${() => void browse(project.url)} />`}
      <${IconButton} icon="reload" label=${t('reload')} disabled=${busy} onClick=${() => setTurn(turn + 1)} />
    </div>
    ${problem && html`<${Problem} problem=${problem} onRetry=${reload} />`}
    ${project
      ? html`<${Project} key=${project.id} state=${state} onChange=${onChange} onOpen=${onOpen} turn=${turn} onBusy=${setBusy} />`
      : html`<div class="scroll">${!said && !problem && html`<p class="note">${t('loading')}</p>`}${said && !all.length && html`<p class="empty">${t('projects-none')}</p>`}<ul class="list">${all.map((one) => html`<li key=${one.id}><button type="button" tabindex="0" class="item" onClick=${() => onChange({ ...state, project: { host: one.host, id: one.id, title: one.title, url: one.url }, view: null })}><span class="what"><b>${one.title}</b><span class="line muted">${one.owner} #${one.number}</span></span></button></li>`)}</ul></div>`}
  `;
}
