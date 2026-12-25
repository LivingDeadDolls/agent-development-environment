// エージェントへの指示の欄と、一緒に渡すもの。タスクを始める画面と、動いているエージェントに送る画面で使う
import { useEffect, useState } from './vendor/hooks.js';
import { useKept } from './act.js';
import { html, t } from './base.js';
import { message } from './hand.js';
import { Area, Button } from './parts.js';

/**
 * 指示と、渡すもの。{ text: 渡す文（読み終わるまで null）, chosen: 選んだものの id, fields: 画面の欄, keep: 送った後に呼ぶ }。
 * kind は「ask-<kind>」の指示。items は [{ id, title, detail, off }] で、off は初めは選ばないもの。
 * read は、渡す文を読むもの（id → 文 の Map を返す）。読めなければ、理由を投げる
 */
export function useAsk({ kind, one, items, read }) {
  /** 利用者が決めた指示。種類ごと */
  const [asks, setAsks, ready] = useKept('asks', {});
  const [typed, setTyped] = useState(null);
  const [again, setAgain] = useState(false);
  const [chosen, setChosen] = useState(() => new Set(items.filter(({ off }) => !off).map(({ id }) => id)));
  const [texts, setTexts] = useState(null);
  const [error, setError] = useState('');
  useEffect(() => {
    let live = true;
    read().then((found) => live && setTexts(found), (e) => live && setError(e.message));
    return () => (live = false);
  }, []);
  const plain = t(`ask-${kind}`);
  const own = asks[kind] ?? plain;
  const ask = typed ?? own;
  const text = ready && texts && message(ask, one, items.filter(({ id }) => chosen.has(id) && texts.get(id)).map(({ id }) => texts.get(id)));
  const press = (id) => {
    const next = new Set(chosen);
    if (!next.delete(id)) next.add(id);
    setChosen(next);
  };
  return {
    text,
    chosen,
    keep: () => again && ask !== own && setAsks({ ...asks, [kind]: ask === plain ? undefined : ask }),
    fields: html`
      <label>${t('prompt')}<${Area} value=${ask} onInput=${setTyped} disabled=${!ready} rows="3" most=${220} /></label>
      ${(ask !== own || ask !== plain) &&
      html`<div class="row">
        ${ask !== own && html`<label class="check"><input type="checkbox" checked=${again} onChange=${(event) => setAgain(event.currentTarget.checked)} />${t('ask-again')}</label>`}
        <span class="grow"></span>
        ${ask !== plain && html`<${Button} small label=${t('ask-reset')} onClick=${() => setTyped(plain)} />`}
      </div>`}
      ${items.length > 0 &&
      html`<fieldset class="given">
        <legend>${t('given-with')}</legend>
        <div>${items.map(({ id, title, detail }) => html`<label class="check" key=${id}><input type="checkbox" checked=${chosen.has(id)} onChange=${() => press(id)} /><span>${title}${detail && html`<small title=${detail}>${detail}</small>`}</span></label>`)}</div>
      </fieldset>`}
      ${error
        ? html`<p class="error" role="alert">${error}</p>`
        : html`<details class="whole"><summary>${t('given-whole')}</summary><pre>${text ?? t('loading')}</pre></details>`}
    `,
  };
}
