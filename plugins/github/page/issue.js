// Issue を作る画面と、閉じる・開き直す操作
import { useRef, useState } from './vendor/hooks.js';
import { tell, useKept, Writer, writer } from './act.js';
import { html, t, useLoad } from './base.js';
import { labelColor, Pick } from './choose.js';
import { Confirm } from './merge.js';
import { Dialog, Icon, Menu, Problem } from './parts.js';

const REASONS = ['COMPLETED', 'NOT_PLANNED', 'DUPLICATE'];

/** 理由を選んで閉じる */
function Close({ issue, place, write, onClose }) {
  const [reason, setReason] = useState('COMPLETED');
  const [of, setOf] = useState('');
  const number = /^#?(\d+)$/.exec(of.trim())?.[1];
  const twin = reason === 'DUPLICATE';
  const send = () => write('close-issue', { id: issue.id, reason, of: twin ? Number(number) : null });
  return html`
    <${Dialog} title=${t('confirm-close-title', { number: issue.number })} submit=${t('confirm-close-submit')} disabled=${twin && !number} run=${send} onClose=${onClose}>
      <fieldset>${REASONS.map((one) => html`<label class="check" key=${one}><input type="radio" name="reason" checked=${reason === one} onChange=${() => setReason(one)} /><span>${t(`reason-${one.toLowerCase()}`)}<small>${t(`reason-${one.toLowerCase()}-detail`)}</small></span></label>`)}</fieldset>
      ${twin && html`<label>${t('duplicate-of')}<input value=${of} placeholder="#123" onInput=${(event) => setOf(event.currentTarget.value)} autocomplete="off" spellcheck=${false} /></label>`}
      <p class="note">${t('will-close-issue', { repo: place.repo, number: issue.number })}</p>
    <//>
  `;
}

/** Issue の操作。{ items, dialog } */
export function useIssue({ issue, place, write }) {
  const [asking, setAsking] = useState(null);
  const onClose = () => setAsking(null);
  const values = { repo: place.repo, number: issue.number };
  const item = issue.state === 'OPEN' ? issue.viewerCanClose && { label: t('do-close'), icon: 'done', lined: true, onClick: () => setAsking('close') } : issue.viewerCanReopen && { label: t('do-reopen'), icon: 'issue', lined: true, onClick: () => setAsking('reopen') };
  return {
    items: [item],
    dialog: asking === 'close' ? html`<${Close} issue=${issue} place=${place} write=${write} onClose=${onClose} />` : asking && html`<${Confirm} name="reopen" values=${values} onRun=${() => write('reopen-issue', { id: issue.id })} onClose=${onClose} />`,
  };
}

/** 選んだラベルか担当。押すと、選ぶ画面が開く */
function Chosen({ kind, place, chosen, onChange }) {
  const [open, setOpen] = useState(false);
  const rows = [...chosen.values()];
  return html`
    <div class="chosen">
      <button type="button" tabindex="0" class="plain muted" aria-expanded=${open} onClick=${() => setOpen(!open)}><span class=${`fold ${open ? 'open' : ''}`}><${Icon} name="down" size=${12} /></span>${t(`choose-${kind}-new`)}</button>
      ${rows.map(({ id, name, color }) => html`<span key=${id} class=${color ? 'label' : 'tag'} style=${color ? labelColor(color) : ''}>${name}</span>`)}
      ${open && html`<${Pick} kind=${kind} place=${place} chosen=${chosen} onChange=${onChange} />`}
    </div>
  `;
}

/** 新しい Issue。書きかけは、作るまで残る。作ったら onMade(番号) */
export function NewIssue({ host, repo, onMade }) {
  const { said, problem, reload } = useLoad(() => 3600, 'compose', host, repo);
  const name = `issue-${repo.replace(/\W/g, '-')}`;
  const [draft, setDraft, ready] = useKept(name, { title: '', labels: [], assignees: [] });
  /** 本文。[文, 変える, 読み終えたか] */
  const text = useKept(`${name}-body`, '');
  const hand = useRef(null);
  const repository = said?.data?.repository;
  if (!repository) return problem ? html`<${Problem} problem=${problem} onRetry=${reload} />` : html`<p class="note">${t('loading')}</p>`;
  if (!repository.hasIssuesEnabled) return html`<p class="empty">${t('issues-off')}</p>`;
  const place = { host, repo };
  // ラベルと担当は、書き込める人だけが付けられる
  const staff = ['TRIAGE', 'WRITE', 'MAINTAIN', 'ADMIN'].includes(repository.viewerPermission);
  const pick = (kind) => ({ kind, place, chosen: new Map(draft[kind].map((row) => [row.id, row])), onChange: (next) => setDraft({ ...draft, [kind]: [...next.values()] }) });
  const send = async (body) => {
    const made = await writer(place)('issue', { id: repository.id, title: draft.title.trim(), body, labels: draft.labels.map(({ id }) => id), assignees: draft.assignees.map(({ id }) => id), forget: [name, `${name}-body`] });
    setDraft({ title: '', labels: [], assignees: [] });
    text[1]('');
    tell(t('issue-made', { number: made.number }));
    onMade(made.number);
  };
  const templates = repository.issueTemplates ?? [];
  return html`
    <div class="compose">
      <h1>${t('new-issue')}</h1>
      <label>${t('pull-title')}<input value=${draft.title} disabled=${!ready} onInput=${(event) => setDraft({ ...draft, title: event.currentTarget.value })} autocomplete="off" spellcheck=${false} /></label>
      ${templates.length > 0 &&
      html`<div class="row"><${Menu}
        label=${t('issue-template')}
        text=${t('issue-template')}
        disabled=${!ready || !text[2]}
        items=${templates.map(({ name, about, title, body }) => ({
          label: name,
          detail: about,
          onClick: () => {
            if (title && !draft.title) setDraft({ ...draft, title });
            hand.current.put(body ?? '');
          },
        }))}
      /></div>`}
      <${Writer} own=${text} place=${place} submit=${t('make-issue')} hint=${t('pull-body')} empty disabled=${!draft.title.trim()} hand=${hand} rows="10" onSend=${send}>
        ${staff && html`<${Chosen} ...${pick('labels')} /><${Chosen} ...${pick('assignees')} />`}
        <p class="note">${t('will-make-issue', { repo })}</p>
      <//>
    </div>
  `;
}
