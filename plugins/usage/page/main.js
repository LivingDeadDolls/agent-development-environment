// 使用量のページ。調べて言葉にするのは limits.pl で、ここは並べるだけ
const $ = (id) => document.getElementById(id);
/** 画面の言語。アプリが、開いた後に付ける */
const lang = await new Promise((done) => {
  const root = document.documentElement;
  const look = () => root.lang && done(root.lang);
  new MutationObserver(look).observe(root, { attributeFilter: ['lang'] });
  look();
});
const all = await (await fetch('/texts.json')).json();
const texts = (all[lang] ?? all.en).page;

/** 要素を作る。props は、そのまま持たせる（文字は textContent で入るので、名前に何が書いてあっても安全） */
function make(tag, props = {}, ...children) {
  const element = Object.assign(document.createElement(tag), props);
  element.append(...children.filter((child) => child != null));
  return element;
}

/** 割合の棒。目印は、均等に使ったときに今いるはずの所 */
function meter({ ratio, mark }) {
  const fill = make('i');
  fill.style.width = `${ratio}%`;
  const line = mark === null ? null : make('b');
  if (line) line.style.left = `${mark}%`;
  const bar = make('div', { className: 'meter' }, fill, line);
  bar.setAttribute('aria-hidden', 'true');
  return bar;
}

const row = (one) =>
  make('div', { className: `window ${one.tone}`, title: one.detail }, make('span', {}, one.title), meter(one), make('span', { className: 'value' }, one.value), one.pace && make('span', { className: 'pace' }, one.pace));

function account({ service, name, account, folder, active, at, rows, note }) {
  const use = make('button', { type: 'button', onclick: () => act(() => plugin.run('use', service, folder)) }, texts.use);
  return make(
    'li',
    { className: 'account' },
    make(
      'div',
      { className: 'head' },
      make('h3', {}, name),
      account ? make('span', { className: 'name' }, account) : null,
      active ? make('span', { className: 'active' }, texts.active) : null,
      make('span', { className: 'at' }, at ? texts.checked.replace('{time}', at) : ''),
      active ? null : use,
    ),
    ...rows.map(row),
    note ? make('p', { className: 'note' }, note) : null,
  );
}

/** 調べて、並べる。調べている間は、前のものを薄く残す */
async function refresh(...args) {
  document.body.classList.add('busy');
  $('refresh').disabled = true;
  try {
    $('limits').replaceChildren(...JSON.parse(await plugin.run('limits', ...args)).map(account));
    $('error').textContent = '';
  } catch (e) {
    $('error').textContent = e.message;
  }
  document.body.classList.remove('busy');
  $('refresh').disabled = false;
}

/** 前のものが終わってから始める。後から頼んだほうの結果が残るように */
let turn = null;
const load = (...args) => (turn = Promise.resolve(turn).then(() => refresh(...args)));

/** 頼んだことを済ませてから、読み直す */
async function act(what) {
  try {
    await what();
  } catch (e) {
    $('error').textContent = e.message;
    return;
  }
  await load();
}

for (const element of document.querySelectorAll('[data-text]')) element.textContent = texts[element.dataset.text];
document.body.hidden = false;
$('refresh').onclick = () => load('now');
await load();
// 見に戻ったときに読み直す。間隔を決めて動かさないのは、隠れている間も、エージェントに聞き続けてしまうため
addEventListener('focus', () => load());
