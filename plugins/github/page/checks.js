// CI のチェック。落ちたもの・動いているものを先に出し、通ったものはたたむ
import { useContext, useEffect, useState } from './vendor/hooks.js';
import { browse, html, load, number, t, took } from './base.js';
import { Giving } from './give.js';
import { Button, Icon, IconButton, Mark, Problem } from './parts.js';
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

/** 大きさ（「1.2 MB」） */
const sizeOf = (bytes) => (bytes < 1e6 ? `${number(Math.ceil(bytes / 1e3))} KB` : `${number(Math.round(bytes / 1e5) / 10)} MB`);

/** GitHub Actions が残したファイル（成果物）。数が分からないので、開いたときに聞く */
function Artifacts({ host, repo, runs }) {
  const [open, setOpen] = useState(false);
  const [got, setGot] = useState(null);
  const ask = async () => setGot(await load(60, 'artifacts', host, repo, ...runs));
  useEffect(() => void (open && ask()), [open, runs.join()]);
  const files = got?.said?.flatMap(({ artifacts }) => artifacts) ?? [];
  return html`
    <button type="button" tabindex="0" class="plain muted" aria-expanded=${open} onClick=${() => setOpen(!open)}><span class=${`fold ${open ? 'open' : ''}`}><${Icon} name="down" size=${12} /></span>${t('artifacts')}</button>
    ${open &&
    html`
      ${got?.problem && html`<${Problem} problem=${got.problem} onRetry=${ask} />`}
      ${!got && html`<p class="note">${t('loading')}</p>`}
      ${got?.said && !files.length && html`<p class="note">${t('artifacts-none')}</p>`}
      <ul class="checks">${files.map(({ id, name, size_in_bytes: size, expired, workflow_run: from }) => html`<li key=${id}><div class="row"><div class="plain grow"><span class="name">${name}</span><span class="muted">${expired ? t('artifact-expired') : sizeOf(size)}</span></div>${!expired && html`<${IconButton} icon="link" label=${t('open-in-browser')} onClick=${() => void browse(`https://${host}/${repo}/actions/runs/${from?.id}/artifacts/${id}`)} />`}</div></li>`)}</ul>
    `}
  `;
}

/** 数だけの、短いまとめ（「✕ 2 ● 1 ✓ 14」） */
export function CheckCounts({ pull }) {
  const counts = countsOf(pull);
  const shown = ['failed', 'running', 'passed'].filter((state) => counts[state]);
  return shown.map((state) => html`<span class="count"><${Mark} state=${state} label=${t(`checks-${state}`, { count: counts[state] })} />${counts[state]}</span>`);
}

/** files なら、成果物も出す */
export function Checks({ host, pull, actions, files }) {
  const checks = checksOf(pull);
  const giving = useContext(Giving);
  const [all, setAll] = useState(false);
  if (!checks.length) return null;
  const repo = pull.repository.nameWithOwner;
  const front = checks.filter(({ state }) => state === 'failed' || state === 'running');
  const rest = checks.filter((check) => !front.includes(check));
  const total = pull.statusCheckRollup.contexts.totalCount;
  const runs = [...new Set(checks.map(({ run }) => run).filter(Boolean))];
  const rows = (some) => html`<ul class="checks">${some.map((check) => html`<${Check} key=${check.id} host=${host} repo=${repo} check=${check} />`)}</ul>`;
  return html`
    <section>
      <header><h2>${t('checks')}</h2><${CheckCounts} pull=${pull} /><span class="grow"></span>${actions}</header>
      ${rows(front)}
      ${giving && pull.state === 'OPEN' && front.some(({ state }) => state === 'failed') && html`<p class="actions"><${Button} small label=${t('give-checks')} onClick=${giving.checks} /></p>`}
      ${rest.length > 0 && html`<button type="button" tabindex="0" class="plain muted" aria-expanded=${all} onClick=${() => setAll(!all)}><span class=${`fold ${all ? 'open' : ''}`}><${Icon} name="down" size=${12} /></span>${t('checks-rest', { count: rest.length })}</button>`}
      ${all && rows(rest)}
      ${total > 100 && html`<p class="note">${t('checks-cut', { count: total })}</p>`}
      ${files && runs.length > 0 && html`<${Artifacts} host=${host} repo=${repo} runs=${runs} />`}
    </section>
  `;
}
