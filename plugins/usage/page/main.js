// 使用量のページ。上限（limits.js）と、トークンと費用（tokens.js）を並べる
import { account } from './limits.js';
import { t } from './parts.js';
import { tokens } from './tokens.js';

const $ = (id) => document.getElementById(id);
/** 選んでいるもの。タブに覚えておく。サイドパネルには覚える所が無いので、失敗してもよい */
let view = { span: '7d', by: 'model', unit: 'cost', ...(await plugin.load()) };
let found = null;
let timer = 0;

/** 調べている間は、前のものを薄く残す */
async function during(element, act) {
  element.classList.add('busy');
  try {
    await act();
    $('error').textContent = '';
  } catch (e) {
    $('error').textContent = e.message;
  }
  element.classList.remove('busy');
}

const loadLimits = (...args) =>
  during($('limits'), async () => {
    const accounts = JSON.parse(await plugin.run('limits', ...args));
    $('limits').replaceChildren(...accounts.map((one) => account(one, use)));
  });
const use = (service, folder) => during($('limits'), () => plugin.run('use', service, folder)).then(() => loadLimits());

const draw = () => $('tokens').replaceChildren(...tokens(found, view, pick, () => during($('tokens'), () => plugin.run('tokens', 'allow')).then(loadTokens)));
const loadTokens = () =>
  during($('tokens'), async () => {
    clearTimeout(timer);
    const { span } = view;
    const answer = JSON.parse(await plugin.run('tokens', span));
    // 待つ間に、ほかの期間を選んだ
    if (span !== view.span) return;
    found = answer;
    draw();
    if (found.counting) timer = setTimeout(loadTokens, 1500);
  });
function pick(change) {
  view = { ...view, ...change };
  plugin.save(view).catch(() => {});
  draw();
  if (change.span) void loadTokens();
}

for (const element of document.querySelectorAll('[data-text]')) element.textContent = t(element.dataset.text);
document.body.hidden = false;
/** 続けて頼まれても、1 つずつ */
let turn = Promise.resolve();
const load = (...args) => (turn = turn.then(() => Promise.all([loadLimits(...args), loadTokens()])));
$('refresh').onclick = () => load('now');
await load();
// 見に戻ったときに読み直す。間隔を決めて動かさないのは、隠れている間も、エージェントに聞き続けてしまうため
addEventListener('focus', () => load());
