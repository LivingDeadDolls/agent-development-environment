// 使ったトークンと、おおよその費用。数えて値段を付けるのは tokens.pl で、ここは、分け方を選んで並べるだけ
import { choice, lang, make, meter, t } from './parts.js';

const SERVICES = { claude: 'Claude', codex: 'Codex' };
const SPANS = ['24h', '7d', '30d', '90d'];
/** 分け方 → 区切りごとの数（tokens.pl の cells の 1 行）のうち、名前にする列 */
const COLUMNS = { model: 3, project: 4, account: 2, date: 0 };
/** 表に出す行の数。残りは 1 行にまとめる */
const MOST = 12;

const compact = new Intl.NumberFormat(lang, { notation: 'compact', maximumFractionDigits: 1 });
const money = new Intl.NumberFormat('en-US', { style: 'currency', currency: 'USD' });
const sum = (rows, at) => rows.reduce((total, row) => total + row[at], 0);
/** 数の列。cells は 5 から、talks は 4 から、入力・出力・キャッシュの読み・書き・費用・返事の数 */
const tokensOf = (rows, from) => [0, 1, 2, 3].reduce((total, i) => total + sum(rows, from + i), 0);
const baseName = (path) => path.replace(/\/+$/, '').split('/').pop() || path;

/** 区切りごとの積み上げ棒。乗せるか、キーボードで選ぶと、その区切りの数が上に出る */
function chart({ buckets, cells }, valueOf, show) {
  const services = Object.keys(SERVICES).filter((service) => cells.some((cell) => cell[1] === service));
  const columns = buckets.map((name, i) => ({ name, parts: services.map((service) => [service, valueOf(cells.filter((cell) => cell[0] === i && cell[1] === service))]) }));
  const highest = Math.max(...columns.map(({ parts }) => parts.reduce((total, [, value]) => total + value, 0)));
  const every = parts(services, valueOf, cells);
  const said = make('p', { className: 'said' }, ...every);
  const plot = make('div', { className: 'plot' });
  plot.setAttribute('role', 'img');
  plot.setAttribute('aria-label', t('chart', { most: show(highest) }));
  for (const { name, parts } of columns) {
    const column = make('div', { className: 'column' });
    for (const [service, value] of parts) {
      if (!value) continue;
      const part = make('i', { className: service });
      part.style.height = `${(value / highest) * 100}%`;
      column.append(part);
    }
    column.onpointerenter = () => said.replaceChildren(make('strong', {}, name), ...named(parts, show));
    plot.append(column);
  }
  plot.onpointerleave = () => said.replaceChildren(...every);
  const few = [0, Math.floor((buckets.length - 1) / 2), buckets.length - 1];
  return [said, make('div', { className: 'most' }, show(highest)), plot, make('div', { className: 'ticks' }, ...few.map((i) => make('span', {}, buckets[i])))];

  function parts(services, valueOf, cells) {
    return named(
      services.map((service) => [service, valueOf(cells.filter((cell) => cell[1] === service))]),
      show,
    );
  }
}
/** 凡例を兼ねた、サービスごとの数 */
const named = (parts, show) => parts.map(([service, value]) => make('span', { className: 'key' }, make('i', { className: service }), `${SERVICES[service]} ${show(value)}`));

/** 分けて、多い順に並べた表 */
function table(found, by, costly) {
  const groups = new Map();
  const add = (key, name, title, rows, from) => {
    const group = groups.get(key) ?? { name, title, tokens: 0, cost: 0 };
    group.tokens += tokensOf(rows, from);
    group.cost += sum(rows, from + 4);
    groups.set(key, group);
  };
  if (by === 'talk') found.talks.forEach((talk, i) => add(i, `${talk[0]} ・ ${baseName(talk[3])}`, `${SERVICES[talk[1]]} ${talk[3]}`, [talk], 4));
  else
    for (const cell of found.cells) {
      const key = cell[COLUMNS[by]];
      const name = { model: key, project: baseName(String(key)) || t('unknown'), account: `${SERVICES[cell[1]]} ${key}`, date: found.buckets[key] }[by];
      add(by === 'account' ? name : key, name, by === 'project' ? key : '', [cell], 5);
    }
  const value = (group) => (costly ? group.cost : group.tokens);
  // 時期は新しい順、ほかは多い順
  const rows = by === 'date' ? [...groups].sort(([a], [b]) => b - a).map(([, group]) => group) : [...groups.values()].sort((a, b) => value(b) - value(a) || b.tokens - a.tokens);
  const rest = by === 'talk' ? found.talkCount - rows.length : 0;
  const shown = rows.slice(0, MOST);
  const others = rows.slice(MOST);
  if (others.length + rest) shown.push({ name: t('others', { count: others.length + rest }), title: '', tokens: others.reduce((total, group) => total + group.tokens, 0), cost: others.reduce((total, group) => total + group.cost, 0), hidden: rest > 0 });
  const highest = Math.max(...shown.map(value), 0);
  return shown.map((group) =>
    make('div', { className: 'window', title: group.title }, make('span', { className: 'clip' }, group.name), meter(highest && (value(group) / highest) * 100), make('span', { className: 'value' }, group.hidden ? '' : `${money.format(group.cost)} ・ ${compact.format(group.tokens)}`)),
  );
}

/** view は、選んでいるもの（{ span, by, unit }）。pick は、その一部を変えて出し直す。allow は、読んでよいと決めて数え始める */
export function tokens(found, view, pick, allow) {
  if (!found.allowed) return [make('p', { className: 'note' }, t('tokensAsk')), make('button', { type: 'button', onclick: allow }, t('tokensStart'))];
  const { counting, cells, unpriced } = found;
  const costly = view.unit === 'cost';
  const show = costly ? (value) => money.format(value) : (value) => t('count', { count: compact.format(value) });
  const valueOf = (rows) => (costly ? sum(rows, 9) : tokensOf(rows, 5));
  const left = Object.entries(unpriced);
  return [
    make(
      'div',
      { className: 'filters' },
      choice(t('span'), SPANS.map((span) => [span, t(span)]), view.span, (span) => pick({ span })),
      choice(t('unit'), [['cost', t('cost')], ['tokens', t('token')]], view.unit, (unit) => pick({ unit })),
    ),
    counting ? make('div', { className: 'counting' }, make('span', {}, t('counting')), meter((counting.done / counting.total) * 100)) : null,
    ...(cells.length
      ? [
          make(
            'dl',
            { className: 'figures' },
            ...[
              ['costTotal', money.format(sum(cells, 9))],
              ['tokenTotal', compact.format(tokensOf(cells, 5))],
              ['input', compact.format(sum(cells, 5))],
              ['output', compact.format(sum(cells, 6))],
              ['cacheRead', compact.format(sum(cells, 7))],
              ['cacheWrite', compact.format(sum(cells, 8))],
              ['talks', found.talkCount.toLocaleString(lang)],
            ].map(([key, value]) => make('div', {}, make('dt', {}, t(key)), make('dd', {}, value))),
          ),
          ...chart(found, valueOf, show),
          choice(t('by'), [...Object.keys(COLUMNS), 'talk'].map((by) => [by, t(`by-${by}`)]), view.by, (by) => pick({ by })),
          ...table(found, view.by, costly),
        ]
      : counting
        ? []
        : [make('p', { className: 'note' }, t('empty'))]),
    make('p', { className: 'note' }, t('priceNote', { date: found.checked })),
    left.length ? make('p', { className: 'note' }, t('unpriced', { models: left.map(([model, count]) => `${model}（${compact.format(count)}）`.replace(/（(.*)）/, lang === 'ja' ? '（$1）' : ' ($1)')).join(', ') })) : null,
  ].filter(Boolean);
}
