// CI のチェック。落ちたもの・動いているものを先に出し、通ったものはたたむ
import { useEffect, useState } from './vendor/hooks.js';
import { browse, html, load, t, took } from './base.js';
import { Icon, IconButton, Mark, Problem } from './parts.js';
import { checksOf, countsOf } from './pull.js';

/** 落ちたジョブの記録。落ちたステップの、最後のエラーまで */
function Log({ host, repo, check }) {
  const [got, setGot] = useState(null);
  const ask = async (most) => setGot(await load(most, 'log', host, repo, check.job));
  // 終わったジョブの記録は、もう変わらない
  useEffect(() => void ask(86400), [check.job]);
  if (!got) return html`<p class="note">${t('loading')}</p>`;
  if (got.problem && !got.said) return html`<${Problem} problem=${got.problem} onRetry=${() => (setGot(null), void ask(0))} />`;
  const { step, lines, cut } = got.said;
  return html`
    ${step && html`<p class="note">${t('failed-step', { step })}</p>`}
    <pre class="log" tabindex="0" ref=${(element) => element && !element.dataset.placed && ((element.dataset.placed = '1'), (element.scrollTop = element.scrollHeight))}>${cut && html`<i>${t('log-cut')}</i>`}${lines.map(({ text, error }) => html`<span class=${error ? 'failed' : ''}>${text || ' '}</span>`)}</pre>
  `;
}

/** チェック 1 つ。記録を読めるものは、押すと開く */
function Check({ host, repo, check }) {
  const [open, setOpen] = useState(false);
  const readable = check.job && check.state === 'failed';
  const time = check.state === 'skipped' ? '' : took(check.start, check.end);
  const body = html`
    <${Mark} state=${check.state} label=${t(`check-${check.word}`)} />
    <span class="name">${check.group && html`<span class="muted">${check.group} / </span>`}${check.name}</span>
    <span class="muted">${check.word === 'waiting' ? t('check-waiting') : time}</span>
  `;
  return html`
    <li>
      <div class="row">
        ${readable ? html`<button type="button" tabindex="0" class="plain grow" aria-expanded=${open} onClick=${() => setOpen(!open)}><span class=${`fold ${open ? 'open' : ''}`}><${Icon} name="down" size=${12} /></span>${body}</button>` : html`<div class="plain grow">${body}</div>`}
        ${check.url && html`<${IconButton} icon="link" label=${t('open-in-browser')} onClick=${() => void browse(check.url)} />`}
      </div>
      ${check.detail && check.state === 'failed' && html`<p class="note">${check.detail}</p>`}
      ${open && html`<${Log} host=${host} repo=${repo} check=${check} />`}
    </li>
  `;
}

/** 数だけの、短いまとめ（「✕ 2 ● 1 ✓ 14」） */
export function CheckCounts({ pull }) {
  const counts = countsOf(pull);
  const shown = ['failed', 'running', 'passed'].filter((state) => counts[state]);
  return shown.map((state) => html`<span class="count"><${Mark} state=${state} label=${t(`checks-${state}`, { count: counts[state] })} />${counts[state]}</span>`);
}

export function Checks({ host, pull, actions }) {
  const checks = checksOf(pull);
  const [all, setAll] = useState(false);
  if (!checks.length) return null;
  const repo = pull.repository.nameWithOwner;
  const front = checks.filter(({ state }) => state === 'failed' || state === 'running');
  const rest = checks.filter((check) => !front.includes(check));
  const total = pull.statusCheckRollup.contexts.totalCount;
  const rows = (some) => html`<ul class="checks">${some.map((check) => html`<${Check} key=${check.id} host=${host} repo=${repo} check=${check} />`)}</ul>`;
  return html`
    <section>
      <header><h2>${t('checks')}</h2><${CheckCounts} pull=${pull} /><span class="grow"></span>${actions}</header>
      ${rows(front)}
      ${rest.length > 0 && html`<button type="button" tabindex="0" class="plain muted" aria-expanded=${all} onClick=${() => setAll(!all)}><span class=${`fold ${all ? 'open' : ''}`}><${Icon} name="down" size=${12} /></span>${t('checks-rest', { count: rest.length })}</button>`}
      ${all && rows(rest)}
      ${total > 100 && html`<p class="note">${t('checks-cut', { count: total })}</p>`}
    </section>
  `;
}
