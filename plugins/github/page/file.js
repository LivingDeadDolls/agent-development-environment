// ファイル 1 つの差分と、その行へのコメント
import { useEffect, useMemo, useState } from './vendor/hooks.js';
import { tell, Writer } from './act.js';
import { browse, html, load, number, run, t } from './base.js';
import { changedIn, fill, markOf, matesOf, pairsOf, rowsOf, spans } from './diff.js';
import { Button, Icon, Menu } from './parts.js';
import { Thread } from './thread.js';

/** ファイルがどう変わったかの印。アプリの「ソース管理」と同じ、git の文字 */
const LETTERS = { added: 'A', removed: 'D', renamed: 'R', copied: 'C' };
export const letterOf = ({ status }) => LETTERS[status] ?? 'M';

/** 行の中の文字。変わった所だけを濃くする */
const Text = ({ row, mate }) => {
  const [head, middle, tail] = changedIn(row.text, mate);
  return middle ? html`${head}<mark>${middle}</mark>${tail}` : row.text || ' ';
};

/** どこへのコメントかの文 */
const spotted = ({ side, start, line }) => (!line ? t('comment-on-file') : t(`comment-on-${start ? 'lines' : 'line'}${side === 'LEFT' ? '-before' : ''}`, { start, line }));

/** 行の番号の間を、↑ と ↓ で動き、Enter で書く（⇧ を押しながらだと、そこまで広げる） */
function walk(event) {
  const cell = event.target.closest('.line[role]');
  const step = { ArrowDown: 'nextElementSibling', ArrowUp: 'previousElementSibling' }[event.key];
  if (!cell || (!step && event.key !== 'Enter' && event.key !== ' ')) return;
  event.preventDefault();
  if (!step) return cell.dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: event.shiftKey }));
  let row = cell.parentElement[step];
  while (row && !row.querySelector(':scope > .line[role]')) row = row[step];
  const next = row ? [...row.querySelectorAll(':scope > .line[role]')] : [];
  (next.find((one) => one.cellIndex === cell.cellIndex) ?? next[0])?.focus();
}

/**
 * 差分の表。here は、書いている行 { side, line, start }。行の番号を押すと、そこに書く。⇧ を押しながらだと、そこまでの何行かに広がる
 */
function Table({ rows, split, wrap, threads, drafts, here, onAt, onGap, render }) {
  const mates = useMemo(() => matesOf(rows), [rows]);
  const first = rows.find(({ kind, far }) => !far && kind !== 'gap' && kind !== 'note');
  const placed = (row) => {
    const on = (one) => one.line === (one.side === 'LEFT' ? row.old : row.new);
    return { talks: threads.filter(on), own: drafts.filter(on), writing: !!here && on(here) };
  };
  const press = (event, row, side) => {
    const own = event.shiftKey ? here : null;
    // 変わっていない行は、新しい側に書く。古い側から広げている途中なら、古い側
    const to = row.kind === 'same' ? (own?.side ?? 'RIGHT') : side;
    const line = to === 'LEFT' ? row.old : row.new;
    const from = own?.side === to ? (own.start ?? own.line) : line;
    const [start, end] = [Math.min(from, line), Math.max(from, line)];
    const wide = spans(rows, to, start, end);
    onAt({ side: to, line: wide ? end : line, start: wide ? start : null });
  };
  const gutter = (row, side) => {
    const line = row?.[side === 'LEFT' ? 'old' : 'new'] ?? null;
    if (line === null) return html`<td class="line"></td>`;
    // 広げて見ている行は、差分の外なので、GitHub がコメントを受け付けない
    if (row.far) return html`<td class="line">${line}</td>`;
    const chosen = here?.side === side && line >= (here.start ?? here.line) && line <= here.line;
    const props = { class: `line can ${chosen ? 'chosen' : ''}`, onClick: (event) => press(event, row, side) };
    // 変わっていない行は、左右のどちらを押しても同じ。読み上げとキーボードには、1 つだけを見せる
    if (side === 'LEFT' && row.kind === 'same') return html`<td ...${props}>${line}</td>`;
    return html`<td ...${props} role="button" tabindex=${row === first ? 0 : -1} aria-label=${spotted({ side, line })}>${line}</td>`;
  };
  const below = (row, span) => {
    const { talks, own, writing } = placed(row);
    return (talks.length > 0 || own.length > 0 || writing) && html`<tr class="talks"><td colspan=${span}><div>${render({ talks, own, writing })}</div></td></tr>`;
  };
  const gap = (row, span) => html`<tr class="gap"><td colspan=${span}><button type="button" tabindex="0" class="plain muted" onClick=${() => onGap(row)}>${row.count === null ? t('show-rest') : t('show-lines', { count: row.count })}</button> <span class="muted">${row.text}</span></td></tr>`;
  const note = (span) => html`<tr class="gap"><td colspan=${span}><span class="muted">${t('no-newline')}</span></td></tr>`;
  if (split)
    return html`<table role="presentation" class="code split wrap" onKeyDown=${walk}><colgroup><col class="numbers" /><col /><col class="numbers" /><col /></colgroup><tbody>${pairsOf(rows).map(([left, right]) => {
      const one = left ?? right;
      if (one.kind === 'gap') return gap(one, 4);
      if (one.kind === 'note') return note(4);
      const cell = (row, side) => html`${gutter(row, side)}<td class=${row ? row.kind : 'none'}>${row && html`<${Text} row=${row} mate=${mates.get(row)} />`}</td>`;
      return html`<tr>${cell(left, 'LEFT')}${cell(right, 'RIGHT')}</tr>${left && left !== right && below(left, 4)}${right && below(right, 4)}`;
    })}</tbody></table>`;
  return html`<table role="presentation" class=${`code ${wrap ? 'wrap' : ''}`} onKeyDown=${walk}><tbody>${rows.map((row) => {
    if (row.kind === 'gap') return gap(row, 3);
    if (row.kind === 'note') return note(3);
    return html`<tr class=${row.kind}>${gutter(row, 'LEFT')}${gutter(row, 'RIGHT')}<td><${Text} row=${row} mate=${mates.get(row)} /></td></tr>${below(row, 3)}`;
  })}</tbody></table>`;
}

/** 手元にためた、まだ送っていないコメント 1 つ。acts は { onSend, onWhole, onRemove }。note は、名前の後ろに付ける文 */
export const Draft = ({ draft, busy, acts, note }) => html`
  <div class="unsent">
    <p class="muted"><span class="tag">${t('not-sent')}</span> ${note}</p>
    <pre>${draft.body}</pre>
    <div class="actions">
      ${acts.onSend && html`<${Button} small label=${t('send-now')} disabled=${busy} onClick=${() => acts.onSend(draft)} />`}
      ${acts.onWhole && html`<${Button} small label=${t('make-whole')} disabled=${busy} onClick=${() => acts.onWhole(draft)} />`}
      <${Button} small label=${t('delete')} disabled=${busy} onClick=${() => acts.onRemove(draft)} />
    </div>
  </div>
`;

/** 提案（suggestion）の書き方。中に ``` があれば、それより長い囲みにする */
function suggestionOf(lines) {
  const fence = '`'.repeat(Math.max(3, ...lines.map((line) => (/`{3,}/.exec(line)?.[0].length ?? 0) + 1)));
  return `${fence}suggestion\n${lines.join('\n')}\n${fence}\n`;
}

/**
 * ファイル 1 つ。fresh は、PR の最新のコミットを見ているか。at は、書いている所（ほかのファイルなら null）。
 * acts は、ためたコメントにすること（Draft）。writing は、書く欄の名前。
 */
export function File({ file, place, oid, fresh, viewed, onViewed, look, threads, drafts, at, onAt, write, onDraft, acts, writing: name, onLink, open, onOpen, busy }) {
  const base = useMemo(() => rowsOf(file.patch, { whole: ['added', 'removed'].includes(file.status) }), [file.patch]);
  const [rows, setRows] = useState(base);
  useEffect(() => setRows(base), [base]);
  const widen = async (gap) => {
    const { said, problem } = await load(86400, 'text', place.host, place.repo, oid, file.filename);
    if (!said) return tell(problem?.text ?? t('problem-gone'), true);
    setRows((rows) => fill(rows, gap, said.lines, 40));
  };
  const check = async (box) => {
    const on = box.checked;
    try {
      await onViewed(file.filename, on);
      onOpen(!on);
    } catch (e) {
      box.checked = !on;
      tell(e.message, true);
    }
  };
  // 今の差分に無い行への会話（古い差分のもの、ファイル全体へのもの）は、上に出す。
  // 行の番号は、最新のコミットのものなので、前のコミットを見ているときも、上に
  const lines = useMemo(() => new Set(rows.flatMap((row) => [`RIGHT ${row.new}`, `LEFT ${row.old}`])), [rows]);
  const inTable = ({ side, line, lost }) => !!line && !lost && lines.has(`${side} ${line}`);
  const talks = threads.map((thread) => ({ thread, side: thread.diffSide, line: thread.line }));
  const loose = talks.filter((talk) => !fresh || !inTable(talk));
  const chosen = at?.line && at.side === 'RIGHT' ? rows.filter((row) => row.new >= (at.start ?? at.line) && row.new <= at.line) : [];
  const editor = () => html`
    <${Writer}
      key=${`${at.side} ${at.line}`}
      name=${name}
      place=${place}
      submit=${t('add-to-review')}
      hint=${spotted(at)}
      insert=${chosen.length > 0 && { label: t('suggest'), text: suggestionOf(chosen.map(({ text }) => text)) }}
      autofocus
      onSend=${(body) => (onDraft({ ...at, body }), onAt(null))}
      onCancel=${() => onAt(null)}
    />
  `;
  const own = (draft) =>
    draft.lost
      ? html`<${Draft} key=${draft.id} draft=${draft} busy=${busy} acts=${{ onWhole: acts.onWhole, onRemove: acts.onRemove }} note=${t('line-lost')} />`
      : html`<${Draft} key=${draft.id} draft=${draft} busy=${busy} acts=${{ onSend: acts.onSend, onRemove: acts.onRemove }} note=${(draft.start || !draft.line) && spotted(draft)} />`;
  const render = ({ talks, own: some, writing }) => html`
    ${talks.map(({ thread }) => html`<${Thread} key=${thread.id} thread=${thread} place=${place} write=${write} onLink=${onLink} inside />`)}
    ${some.map(own)}
    ${writing && editor()}
  `;
  const top = { talks: loose, own: drafts.filter((draft) => !inTable(draft)), writing: !!at && !inTable(at) };
  const letter = letterOf(file);
  return html`
    <section class="file" data-path=${file.filename}>
      <header>
        <button type="button" tabindex="0" class="plain grow" aria-expanded=${open} onClick=${() => onOpen(!open)}><span class=${`fold ${open ? 'open' : ''}`}><${Icon} name="down" size=${12} /></span><span class=${`letter ${letter}`} title=${t(`changed-${letter.toLowerCase()}`)}>${letter}</span><code>${file.previous_filename && `${file.previous_filename} → `}${file.filename}</code></button>
        <span class="count">${file.additions > 0 && html`<span class="plus">+${number(file.additions)}</span>`} ${file.deletions > 0 && html`<span class="minus">−${number(file.deletions)}</span>`}</span>
        ${viewed === 'DISMISSED' && html`<span class="tag">${t('changed-since')}</span>`}
        ${viewed && html`<label class="check" title=${fresh ? '' : t('see-new-first')}><input type="checkbox" checked=${viewed === 'VIEWED'} disabled=${!fresh} onChange=${(event) => void check(event.currentTarget)} />${t('viewed')}</label>`}
        <${Menu} label=${t('file-menu')} items=${[{ label: t('comment-on-file'), icon: 'chat', onClick: () => (onOpen(true), onAt({ side: 'RIGHT', line: null, start: null })) }, { label: t('copy-path'), icon: 'copy', onClick: () => void run('copy', file.filename) }, file.blob_url && { label: t('open-in-browser'), icon: 'link', onClick: () => void browse(file.blob_url) }]} />
      </header>
      ${open &&
      html`
        ${(top.talks.length > 0 || top.own.length > 0 || top.writing) && html`<div class="talks loose">${render(top)}</div>`}
        ${file.patch ? html`<div class="table"><${Table} rows=${rows} split=${look.split} wrap=${look.wrap} threads=${talks.filter((one) => !loose.includes(one))} drafts=${drafts.filter(inTable)} here=${at && inTable(at) ? at : null} onAt=${(spot) => onAt({ ...spot, ...markOf(rows, spot) })} onGap=${widen} render=${render} /></div>` : html`<p class="note">${file.changes ? t('too-large') : file.status === 'renamed' ? t('only-renamed') : t('not-text')}</p>`}
      `}
    </section>
  `;
}
