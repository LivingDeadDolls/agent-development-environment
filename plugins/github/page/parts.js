// 見た目の部品。大きさと形は、アプリの部品（Button・IconButton・Menu・Dialog）にそろえる
import { useEffect, useId, useLayoutEffect, useRef, useState } from './vendor/hooks.js';
import { html, t } from './base.js';

/** アイコン（名前 → 24x24 の線の座標）。形の決まりは、アプリのものと同じ */
const PATHS = {
  check: 'M5 12.5l4.5 4.5L19 7.5',
  close: 'M6.5 6.5l11 11M17.5 6.5l-11 11',
  dot: 'M8 12a4 4 0 1 0 8 0 4 4 0 1 0-8 0',
  skip: 'M7 12h10',
  open: 'M4.5 6a2 2 0 1 0 4 0 2 2 0 1 0-4 0M4.5 18a2 2 0 1 0 4 0 2 2 0 1 0-4 0M15.5 18a2 2 0 1 0 4 0 2 2 0 1 0-4 0M6.5 8v8M17.5 16V9a3 3 0 0 0-3-3H11M13.5 3L10.5 6l3 3',
  merged: 'M4.5 6a2 2 0 1 0 4 0 2 2 0 1 0-4 0M4.5 18a2 2 0 1 0 4 0 2 2 0 1 0-4 0M15.5 14a2 2 0 1 0 4 0 2 2 0 1 0-4 0M6.5 8v8M6.5 8c.5 4 4 6 9 6',
  closed: 'M4.5 6a2 2 0 1 0 4 0 2 2 0 1 0-4 0M4.5 18a2 2 0 1 0 4 0 2 2 0 1 0-4 0M15.5 18a2 2 0 1 0 4 0 2 2 0 1 0-4 0M6.5 8v8M17.5 16v-5M15 4l5 5M20 4l-5 5',
  draft: 'M4.5 6a2 2 0 1 0 4 0 2 2 0 1 0-4 0M4.5 18a2 2 0 1 0 4 0 2 2 0 1 0-4 0M15.5 18a2 2 0 1 0 4 0 2 2 0 1 0-4 0M6.5 8v8M17.5 5v.1M17.5 9.5v.1M17.5 14v.1',
  issue: 'M3.5 12a8.5 8.5 0 1 0 17 0 8.5 8.5 0 1 0-17 0M12 11.9v.2M10.8 12a1.2 1.2 0 1 0 2.4 0 1.2 1.2 0 1 0-2.4 0',
  done: 'M3.5 12a8.5 8.5 0 1 0 17 0 8.5 8.5 0 1 0-17 0M8 12.4l2.8 2.8 5.4-5.8',
  dropped: 'M3.5 12a8.5 8.5 0 1 0 17 0 8.5 8.5 0 1 0-17 0M6.5 17.5l11-11',
  alert: 'M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0M12 7.5v5M12 16.4v.1',
  commit: 'M8.5 12a3.5 3.5 0 1 0 7 0 3.5 3.5 0 1 0-7 0M3 12h5.5M15.5 12H21',
  chat: 'M5 5h14a1.5 1.5 0 0 1 1.5 1.5v9A1.5 1.5 0 0 1 19 17h-7l-4.5 3.5V17H5a1.5 1.5 0 0 1-1.5-1.5v-9A1.5 1.5 0 0 1 5 5z',
  eye: 'M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12zM9.2 12a2.8 2.8 0 1 0 5.6 0 2.8 2.8 0 1 0-5.6 0',
  edit: 'M4 20l.8-3.8L16.5 4.5a1.8 1.8 0 0 1 2.6 0l.4.4a1.8 1.8 0 0 1 0 2.6L7.8 19.2z',
  copy: 'M10.5 9h7A1.5 1.5 0 0 1 19 10.5v7a1.5 1.5 0 0 1-1.5 1.5h-7A1.5 1.5 0 0 1 9 17.5v-7A1.5 1.5 0 0 1 10.5 9zM5.5 15H5V5h10v.5',
  link: 'M13.5 5H19v5.5M19 5l-8 8M10 6H6.5A1.5 1.5 0 0 0 5 7.5v10A1.5 1.5 0 0 0 6.5 19h10a1.5 1.5 0 0 0 1.5-1.5V14',
  more: 'M4.5 12a1 1 0 1 0 2 0 1 1 0 1 0-2 0M11 12a1 1 0 1 0 2 0 1 1 0 1 0-2 0M17.5 12a1 1 0 1 0 2 0 1 1 0 1 0-2 0',
  plus: 'M12 5v14M5 12h14',
  reload: 'M20 12a8 8 0 1 1-2.6-5.9L20 8.5M20 4v4.5h-4.5',
  back: 'M15 6l-6 6 6 6',
  down: 'M6 9l6 6 6-6',
  search: 'M4.5 11a6.5 6.5 0 1 0 13 0 6.5 6.5 0 1 0-13 0M16 16l4 4',
};
export const Icon = ({ name, size = 14 }) => html`<svg width=${size} height=${size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d=${PATHS[name]} /></svg>`;

/** 処理中の印。アプリの Spinner と同じ見た目 */
export const Spinner = ({ size = 12 }) => html`<span class="spinner" style=${`width:${size}px;height:${size}px`} aria-hidden="true"></span>`;
/** 読み込み中の行 */
export const Loading = () => html`<p class="note loading"><${Spinner} />${t('loading')}</p>`;

/** 文字の入ったボタン。primary は、その画面でいちばん押してほしい 1 つだけ。busy は、頼まれたことをしている間。tabindex を書かないと、WebKit は Tab で止まらない */
export const Button = ({ label, icon, primary, danger, small, busy, ...rest }) => html`<button type="button" tabindex="0" class=${['button', primary && 'primary', danger && 'danger', small && 'small'].filter(Boolean).join(' ')} ...${rest}>${busy ? html`<${Spinner} />` : icon && html`<${Icon} name=${icon} />`}${label}</button>`;

/** 絵だけのボタン。label は、読み上げの名前と、乗せたときの説明 */
export const IconButton = ({ icon, label, size = 14, ...rest }) => html`<button type="button" tabindex="0" class="icon" aria-label=${label} title=${label} ...${rest}><${Icon} name=${icon} size=${size} /></button>`;

/** 押すと開く一覧。items は { label, icon, detail, selected, danger, lined, onClick }。中身が空なら、何も出さない */
export function Menu({ label, icon = 'more', text, items, ...rest }) {
  const id = useId();
  const list = useRef(null);
  const shown = items.filter(Boolean);
  /** ボタンの下に開く。はみ出す分は、CSS が内側にずらす */
  const place = ({ currentTarget: menu }) => {
    const { left, bottom } = menu.previousElementSibling.getBoundingClientRect();
    menu.style.setProperty('--x', `${left}px`);
    menu.style.setProperty('--y', `${bottom}px`);
  };
  const enter = ({ newState, currentTarget: menu }) => newState === 'open' && (menu.querySelector('[aria-current]') ?? menu.querySelector('button:enabled'))?.focus();
  const move = (event) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const rows = [...event.currentTarget.querySelectorAll('button:enabled')];
    rows[(rows.indexOf(document.activeElement) + step + rows.length) % rows.length]?.focus();
  };
  if (!shown.length) return null;
  return html`
    <button type="button" tabindex="0" class=${text ? 'button' : 'icon'} popovertarget=${id} aria-haspopup="menu" aria-label=${text ? undefined : label} title=${text ? undefined : label} ...${rest}>${text}<${Icon} name=${text ? 'down' : icon} /></button>
    <div id=${id} ref=${list} class="menu" popover="auto" role="menu" aria-label=${label} onBeforeToggle=${place} onToggle=${enter} onKeyDown=${move}>
      ${shown.map(
        ({ label, icon, detail, selected, danger, lined, disabled, onClick }) => html`
          <button
            type="button"
            tabindex="0"
            role="menuitem"
            class=${[danger && 'danger', lined && 'lined'].filter(Boolean).join(' ')}
            aria-current=${selected ? 'true' : undefined}
            disabled=${disabled}
            onClick=${() => {
              list.current.hidePopover();
              onClick();
            }}
          >
            ${icon ? html`<${Icon} name=${icon} />` : null}<span>${label}${detail && html`<small>${detail}</small>`}</span>${selected && html`<${Icon} name="check" size=${12} />`}
          </button>
        `,
      )}
    </div>
  `;
}

/**
 * 確かめる画面。children に、何がどこに書かれるかを書く。run が失敗したら、理由を出して開いたまま、済んだら閉じる。
 * danger は元に戻せないもの（初めは「キャンセル」にいるので、Enter では動かない）。
 */
export function Dialog({ title, submit, danger, disabled, run, onClose, children }) {
  const dialog = useRef(null);
  const id = useId();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  useLayoutEffect(() => dialog.current.showModal(), []);
  const send = async (event) => {
    event.preventDefault();
    if (busy) return;
    setBusy(true);
    setError('');
    try {
      await run();
      dialog.current?.close();
    } catch (e) {
      setError(e.message);
    }
    setBusy(false);
  };
  return html`
    <dialog
      ref=${dialog}
      aria-labelledby=${id}
      onClose=${onClose}
      onCancel=${(event) => busy && event.preventDefault()}
      onMouseDown=${(event) => event.target === dialog.current && !busy && dialog.current.close()}
    >
      <form onSubmit=${send}>
        <h2 id=${id}>${title}</h2>
        ${children}
        ${error && html`<p class="error" role="alert">${error}</p>`}
        <footer>
          <${Button} label=${t('cancel')} autofocus=${danger} disabled=${busy} onClick=${() => dialog.current.close()} />
          <button type="submit" tabindex="0" class=${`button ${danger ? 'danger' : 'primary'}`} disabled=${busy || disabled}>${busy && html`<${Spinner} />`}${busy ? t('working') : submit}</button>
        </footer>
      </form>
    </dialog>
  `;
}

/** 聞けなかった理由と、次にすること。前の返事が残っているときは、その上に細く出す */
export function Problem({ problem, onRetry }) {
  const signIn = { signin: 'login', expired: 'login', scopes: 'refresh' }[problem.kind];
  return html`
    <div class="problem" role="status">
      <p>${problem.text}</p>
      ${{ missing: t('hint-missing'), old: t('hint-old') }[problem.kind] && html`<p class="note">${{ missing: t('hint-missing'), old: t('hint-old') }[problem.kind]}</p>`}
      <p class="actions">
        ${signIn && html`<${Button} label=${t('sign-in')} onClick=${() => void plugin.run('signin', signIn, problem.host ?? '').catch(() => {})} />`}
        ${problem.url && html`<${Button} label=${t('open-in-browser')} icon="link" onClick=${() => void plugin.run('browse', problem.url).catch(() => {})} />`}
        ${problem.kind !== 'limited' && html`<${Button} label=${t('retry')} onClick=${onRetry} />`}
      </p>
    </div>
  `;
}

/** 状態の札（オープン、下書きなど）。色だけでなく、絵と文字でも分かるように */
export const State = ({ word, issue }) => {
  const icon = { duplicate: 'dropped', closed: issue ? 'done' : 'closed', open: issue ? 'issue' : 'open' }[word] ?? word;
  return html`<span class=${`state ${word}`}><${Icon} name=${icon} size=${12} />${t(`state-${word}`)}</span>`;
};

/** チェックの印 */
const MARKS = { failed: 'close', passed: 'check', skipped: 'skip' };
export const Mark = ({ state, label }) => html`<span class=${`mark ${state}`} role=${label ? 'img' : undefined} aria-label=${label} title=${label}>${state === 'running' ? html`<${Spinner} size=${11} />` : html`<${Icon} name=${MARKS[state]} size=${12} />`}</span>`;

/** 打っている間も、読み直しで中身が消えない入力欄。大きさは、中身に合わせて伸びる */
export function Area({ value, onInput, most = 400, ...rest }) {
  const area = useRef(null);
  useEffect(() => {
    const one = area.current;
    one.style.height = 'auto';
    one.style.height = `${Math.min(most, one.scrollHeight + 2)}px`;
  }, [value]);
  return html`<textarea ref=${area} value=${value} onInput=${(event) => onInput(event.currentTarget.value)} spellcheck=${false} ...${rest}></textarea>`;
}
