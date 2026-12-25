// コメント 1 つと、行への会話。会話の画面でも、コードの画面でも使う
import { createContext } from './vendor/preact.js';
import { useContext, useRef, useState } from './vendor/hooks.js';
import { lightly, React, Reactions, useRows, Writer } from './act.js';
import { ago, browse, html, load, run, t, when } from './base.js';
import { Giving } from './give.js';
import { Markup } from './markup.js';
import { Button, Dialog, Icon, Menu } from './parts.js';

export const isBot = (author) => author?.__typename === 'Bot';
export const nameOf = (author) => author?.login ?? t('nobody');

/** 編集中の文を覚える所。PR か Issue ごとに 1 つ。{ name, edits, setEdit, latest }。edits は [{ id（題は「title」）, was, text, now }]、latest は、待った後に見る { edits, ready } */
const Edits = createContext(null);
export function Editing({ id, children }) {
  const name = `edits-${id}`;
  const [edits, setEdit, ready] = useRows(name);
  const latest = useRef(null);
  latest.current = { edits, ready };
  return html`<${Edits.Provider} value=${{ name, edits, setEdit, latest }}>${children}<//>`;
}

/**
 * 1 つの文を直す。{ text（直していなければ undefined）, begin（直している間は null）, own, save, cancel, now }。key は、覚えるときの見分け、part は body か title。
 * タブを移っても、読み直しても残る。直し始めた後に、ほかの人が変えていたら、書かずに、その文を now に入れる
 */
export function useEdit({ place, write, id, kind, key = id, part = 'body' }) {
  const { name, edits, setEdit, latest } = useContext(Edits);
  const edit = edits.find((one) => one.id === key);
  const put = (next) => setEdit(key, next && { ...next, id: key });
  const read = async () => {
    const { said, problem } = await load(0, 'source', place.host, id);
    // 読めなかったときに、前に読んだ古い文から直し始めない
    if (problem || !said?.data?.node) throw new Error(problem?.text ?? t('problem-gone'));
    const was = said.data.node[part] ?? '';
    // 前の書きかけと、2 回押したときに先に開いた欄に打ったものを、消さない
    for (let i = 0; i < 100 && !latest.current.ready; i++) await new Promise((done) => setTimeout(done, 100));
    if (latest.current.ready && !latest.current.edits.some((one) => one.id === key)) put({ was, text: was });
  };
  const begin = () => lightly(read());
  const save = async (text) => {
    const { now } = await write('edit', { kind, id, [part]: part === 'title' ? text.replace(/\s+/g, ' ').trim() : text, was: edit.was, sent: { [name]: [key] } });
    if (now === undefined) return put(null);
    // もう一度押せば、これを見たうえで書き換える
    put({ text, was: now, now });
    throw new Error(t('changed-since-edit'));
  };
  return { text: edit?.text, now: edit?.now, own: [edit?.text ?? '', (text) => put({ ...edit, text })], begin: edit ? null : begin, save, cancel: () => put(null) };
}
/** 直している間に、ほかの人が書いた文 */
export const Now = ({ text }) => text !== undefined && html`<details class="now" open><summary>${t('text-now')}</summary><pre>${text}</pre></details>`;

/**
 * コメント 1 つ。kind は書き込むときの種類（comment・review・line・pull・issue）。note は、名前の後ろに付ける文。
 * place は { host, repo }。write が無ければ、読むだけ
 */
export function Comment({ comment, kind = 'comment', author, place, write, onLink, note, minor }) {
  const giving = useContext(Giving);
  const [open, setOpen] = useState(!comment.isMinimized);
  const edit = useEdit({ place, write, id: comment.id, kind });
  const editing = edit.text !== undefined;
  const [removing, setRemoving] = useState(false);
  const at = comment.submittedAt ?? comment.createdAt;
  const items = [
    comment.url && { label: t('copy-link'), icon: 'copy', onClick: () => void run('copy', comment.url) },
    comment.url && { label: t('open-in-browser'), icon: 'link', onClick: () => void browse(comment.url) },
    // 行への会話は、会話ごと送る
    giving && kind !== 'line' && comment.bodyHTML && { label: t('give'), icon: 'play', lined: true, onClick: () => giving.talks(comment) },
    write && comment.viewerCanUpdate && edit.begin && { label: t('edit'), icon: 'edit', lined: true, onClick: () => void edit.begin() },
    write && comment.viewerCanDelete && ['comment', 'line'].includes(kind) && { label: t('delete'), icon: 'close', danger: true, onClick: () => setRemoving(true) },
  ];
  return html`
    <article class=${`comment ${minor ? 'minor' : ''}`}>
      <header>
        <b>${nameOf(author)}</b>${isBot(author) && html`<span class="tag">${t('bot')}</span>`}
        <span class="muted">${note} <span title=${when(at)}>${ago(at)}</span>${comment.lastEditedAt && html`・<span title=${when(comment.lastEditedAt)}>${t('edited')}</span>`}</span>
        <span class="grow"></span>
        ${write && open && html`<${React} one=${comment} write=${write} />`}
        <${Menu} label=${t('comment-menu')} items=${items} />
      </header>
      ${editing
        ? html`<div class="editing"><${Writer} own=${edit.own} place=${place} submit=${t('save')} hint=${t('comment-hint')} autofocus empty onSend=${edit.save} onCancel=${edit.cancel}><${Now} text=${edit.now} /><//></div>`
        : open
          ? comment.bodyHTML && html`<${Markup} source=${comment.bodyHTML} host=${place.host} onLink=${onLink} />`
          : html`<button type="button" tabindex="0" class="plain muted" onClick=${() => setOpen(true)}>${t('show-hidden')}</button>`}
      ${!editing && open && html`<${Reactions} one=${comment} write=${write} />`}
      ${removing &&
      html`<${Dialog} title=${t('delete-comment')} submit=${t('delete')} danger run=${() => write('delete', { kind, id: comment.id })} onClose=${() => setRemoving(false)}><p>${t('delete-comment-detail', { repo: place.repo })}</p><//>`}
    </article>
  `;
}

/** 差分の切れ端の、終わりの何行か（どの行への話か） */
export function Hunk({ hunk, rows = 6 }) {
  const lines = (hunk ?? '').split('\n').filter((line, i) => i > 0 || !line.startsWith('@@')).slice(-rows);
  if (!lines.length) return null;
  return html`<pre class="hunk">${lines.map((line) => html`<span class=${{ '+': 'added', '-': 'removed' }[line[0]] ?? ''}>${line || ' '}</span>`)}</pre>`;
}

/** 行への会話。inside は、差分の中に置いたとき（どの行かは見れば分かるので、切れ端を出さない） */
export function Thread({ thread, place, write, onLink, inside }) {
  const giving = useContext(Giving);
  const [open, setOpen] = useState(!thread.isResolved);
  const [writing, setWriting] = useState(false);
  const [busy, setBusy] = useState(false);
  const line = thread.line ?? thread.originalLine;
  const start = thread.startLine && thread.startLine !== line ? `${thread.startLine}-` : '';
  const { nodes, totalCount } = thread.comments;
  const settle = async () => {
    setBusy(true);
    await lightly(write('resolve', { thread: thread.id, on: !thread.isResolved }));
    setBusy(false);
    setOpen(thread.isResolved);
  };
  return html`
    <div class=${`thread ${thread.isResolved ? 'resolved' : ''}`}>
      <div class="where">
        <button type="button" tabindex="0" class="plain grow" aria-expanded=${open} onClick=${() => setOpen(!open)}>
          <span class=${`fold ${open ? 'open' : ''}`}><${Icon} name="down" size=${12} /></span>
          <code>${inside ? '' : thread.path}${line ? `${inside ? '' : ':'}${start}${line}` : inside ? t('whole-file') : ''}</code>
          ${thread.isOutdated && html`<span class="tag">${t('outdated')}</span>`}${thread.isResolved && html`<span class="tag">${t('resolved')}</span>`}
        </button>
        <span class="muted" title=${t('comments-count', { count: totalCount })}>${totalCount}</span>
      </div>
      ${open &&
      html`
        ${!inside && html`<${Hunk} hunk=${nodes[0]?.diffHunk} />`}
        ${nodes.map((comment) => html`<${Comment} key=${comment.id} comment=${comment} kind="line" author=${comment.author} place=${place} write=${write} onLink=${onLink} note=${comment.state === 'PENDING' ? html`<span class="tag">${t('not-sent')}</span>` : null} minor />`)}
        ${totalCount > nodes.length && html`<p class="note">${t('comments-cut', { count: totalCount })}</p>`}
        ${write &&
        html`<div class="answer">
          ${writing
            ? html`<${Writer} name=${`reply-${thread.id}`} place=${place} submit=${t('reply')} hint=${t('reply-hint')} autofocus onSend=${async (body, forget) => (await write('reply', { thread: thread.id, body, forget }), setWriting(false))} onCancel=${() => setWriting(false)} />`
            : html`<div class="actions">
                ${thread.viewerCanReply && html`<${Button} small label=${t('reply')} onClick=${() => setWriting(true)} />`}
                ${(thread.isResolved ? thread.viewerCanUnresolve : thread.viewerCanResolve) && html`<${Button} small label=${thread.isResolved ? t('unresolve') : t('resolve')} disabled=${busy} onClick=${settle} />`}
                ${giving && html`<${Button} small label=${t('give')} onClick=${() => giving.talks(thread)} />`}
              </div>`}
        </div>`}
      `}
    </div>
  `;
}
