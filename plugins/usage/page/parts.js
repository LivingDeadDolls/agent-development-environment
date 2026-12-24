// ページの部品と、画面の言語の文
/** 画面の言語。アプリが、開いた後に付ける */
export const lang = await new Promise((done) => {
  const root = document.documentElement;
  const look = () => root.lang && done(root.lang);
  new MutationObserver(look).observe(root, { attributeFilter: ['lang'] });
  look();
});
const all = await (await fetch('/texts.json')).json();
const texts = (all[lang] ?? all.en).page;
/** texts.json の page の文 */
export const t = (key, values = {}) => texts[key].replace(/\{(\w+)\}/g, (_, name) => values[name]);

/** 要素を作る。props は、そのまま持たせる（文字は textContent で入るので、名前に何が書いてあっても安全） */
export function make(tag, props = {}, ...children) {
  const element = Object.assign(document.createElement(tag), props);
  element.append(...children.filter((child) => child != null));
  return element;
}

/** 割合の棒。目印は、同じペースで使ったときに今いるはずの所 */
export function meter(ratio, mark = null) {
  const fill = make('i');
  fill.style.width = `${ratio}%`;
  const line = mark === null ? null : make('b');
  if (line) line.style.left = `${mark}%`;
  const bar = make('span', { className: 'meter' }, fill, line);
  bar.setAttribute('aria-hidden', 'true');
  return bar;
}

/** 1 つを選ぶボタンの並び。options は [値, 名前] */
export function choice(label, options, chosen, pick) {
  const group = make('div', { className: 'choice' });
  group.setAttribute('role', 'group');
  group.setAttribute('aria-label', label);
  for (const [value, name] of options) {
    const button = make('button', { type: 'button', onclick: () => pick(value) }, name);
    button.setAttribute('aria-pressed', String(value === chosen));
    group.append(button);
  }
  return group;
}
