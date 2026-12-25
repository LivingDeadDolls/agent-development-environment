// レビューを送る画面。コメント・承認・変更の依頼。手元にためた行のコメントも、一緒に送る
import { useState } from './vendor/hooks.js';
import { tell, useKept } from './act.js';
import { html, t } from './base.js';
import { Area, Dialog } from './parts.js';

const EVENTS = ['COMMENT', 'APPROVE', 'REQUEST_CHANGES'];

/**
 * own は自分の PR（GitHub は、コメントのほかを受け付けない）。fresh は、最新のコミットを見ているか。
 * drafts は、一緒に送る行のコメント。name は、それを覚えている名前。送ったら onSent(送った id)
 */
export function Submit({ pull, place, oid, fresh, own, drafts, name, write, onSent, onClose }) {
  const [event, setEvent] = useState('COMMENT');
  const kept = `review-body-${pull.id}`;
  const [body, setBody, ready] = useKept(kept, '');
  // 中身の無いコメントと、理由の無い変更の依頼は、GitHub が断る
  const lacking = event === 'REQUEST_CHANGES' ? !body.trim() : event === 'COMMENT' ? !body.trim() && !drafts.length : false;
  // 見ていないコミットを、承認も差し戻しもしない
  const stale = !fresh && event !== 'COMMENT';
  const send = async () => {
    const ids = drafts.map(({ id }) => id);
    await write('review', { id: pull.id, oid, event, body: body.trim(), threads: drafts, forget: [kept], sent: { [name]: ids } });
    setBody('');
    onSent(ids);
    tell(t('sent'));
  };
  return html`
    <${Dialog} title=${t('review-title', { number: pull.number })} submit=${t(`review-as-${event.toLowerCase()}`)} disabled=${lacking || stale} run=${send} onClose=${onClose}>
      <fieldset>
        ${EVENTS.map((one) => html`<label class="check" key=${one}><input type="radio" name="event" checked=${event === one} disabled=${own && one !== 'COMMENT'} onChange=${() => setEvent(one)} /><span>${t(`review-as-${one.toLowerCase()}`)}<small>${t(`review-as-${one.toLowerCase()}-detail`)}</small></span></label>`)}
      </fieldset>
      <${Area} value=${body} onInput=${setBody} disabled=${!ready} rows="4" placeholder=${t('review-body')} aria-label=${t('review-body')} />
      ${own && html`<p class="note">${t('own-pull')}</p>`}
      ${stale && html`<p class="note warning">${t('see-new-first')}</p>`}
      <p class="note">${t('will-send-review', { repo: place.repo, number: pull.number })}${drafts.length > 0 && html`<br />${t('will-send-lines', { count: drafts.length })}`}</p>
    <//>
  `;
}
