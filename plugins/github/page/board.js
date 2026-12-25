// GitHub Projects の返事から、板・表・時間の表に並べるものを決める。画面の部品を使わない

/** カードの、その欄の値。{ key: 並べる組の見分け, text, start, end（日付） }。無ければ null */
export function valueOf(card, field) {
  const { content } = card;
  const join = (rows) => (rows?.length ? { key: rows.join(), text: rows.join('、') } : null);
  switch (field?.dataType) {
    case 'TITLE': return { key: content?.title ?? '', text: content?.title ?? '' };
    case 'ASSIGNEES': return join(content?.assignees?.nodes.map(({ login }) => login));
    case 'LABELS': return join(content?.labels?.nodes.map(({ name }) => name));
    case 'REPOSITORY': return join([content?.repository?.nameWithOwner].filter(Boolean));
  }
  const value = card.fieldValues.nodes.find((one) => one.field?.id === field?.id);
  if (!value) return null;
  if (value.optionId) return { key: value.optionId, text: value.name };
  if (value.iterationId) return { key: value.iterationId, text: value.title, start: value.startDate, end: later(value.startDate, value.duration - 1) };
  if (value.date) return { key: value.date, text: value.date, start: value.date, end: value.date };
  const text = value.text ?? value.number;
  return text === undefined || text === null ? null : { key: text, text: String(text) };
}

const later = (date, days) => new Date(Date.parse(date) + days * 86400000).toISOString().slice(0, 10);

/** 欄で選べるもの（板の列）。[{ key, name, color }] */
export function choicesIn(field) {
  if (field?.options) return field.options.map(({ id, name, color }) => ({ key: id, name, color }));
  const { iterations = [], completedIterations = [] } = field?.configuration ?? {};
  return [...completedIterations, ...iterations].map(({ id, title }) => ({ key: id, name: title, color: 'GRAY' }));
}

/** 表に出せる欄。ほかのもの（親の Issue、つながった PR など）は、値を聞いていない */
const SHOWN = ['TITLE', 'ASSIGNEES', 'LABELS', 'REPOSITORY', 'SINGLE_SELECT', 'ITERATION', 'DATE', 'TEXT', 'NUMBER'];

/** 見方を、使う形にする。{ layout, columns: 板の列の欄, group: 表の組の欄, fields: 出す欄, sorts } */
export function viewIn(project, id) {
  const fields = project.fields.nodes.filter(({ dataType }) => SHOWN.includes(dataType));
  const views = project.views.nodes;
  const view = views.find((one) => one.id === id) ?? views[0] ?? { id: '', layout: 'TABLE_LAYOUT', filter: '' };
  const byId = (one) => fields.find((field) => field.id === one?.id);
  const picked = (view.fields?.nodes ?? []).map(byId).filter(Boolean);
  const status = fields.find(({ dataType, name }) => dataType === 'SINGLE_SELECT' && name === 'Status') ?? fields.find(({ dataType }) => dataType === 'SINGLE_SELECT');
  const columns = byId(view.verticalGroupByFields?.nodes[0]) ?? status;
  return {
    ...view,
    // 列にできる欄が無ければ、表で見せる
    layout: view.layout === 'BOARD_LAYOUT' && !choicesIn(columns).length ? 'TABLE_LAYOUT' : view.layout,
    columns,
    group: byId(view.groupByFields?.nodes[0]) ?? null,
    fields: picked.length ? picked : fields,
    sorts: (view.sortByFields?.nodes ?? []).map(({ direction, field }) => ({ field: byId(field), down: direction === 'DESC' })).filter(({ field }) => field),
    dates: fields.filter(({ dataType }) => dataType === 'DATE' || dataType === 'ITERATION'),
  };
}

/** 見方の並べ替え。選ぶ欄は、GitHub で決めた順。値の無いものは、いつも後ろ */
export function sorted(cards, sorts) {
  const rank = (field) => {
    const choices = choicesIn(field).map(({ key }) => key);
    return (value) => (choices.length ? choices.indexOf(value.key) : value.key);
  };
  const by = sorts.map(({ field, down }) => ({ field, down, rank: rank(field) }));
  return [...cards].sort((a, b) => {
    for (const { field, down, rank } of by) {
      const [x, y] = [valueOf(a, field), valueOf(b, field)];
      if (!x && !y) continue;
      if (!x || !y) return x ? -1 : 1;
      const [p, q] = [rank(x), rank(y)];
      if (p !== q) return (p < q ? -1 : 1) * (down ? -1 : 1);
    }
    return 0;
  });
}

/** 組に分ける。選ぶ欄なら、GitHub で決めた順に、空の列も出す。値の無いものは、key が null の組。[{ key, name, color, cards }] */
export function groupsOf(cards, field, { empty = true } = {}) {
  const groups = choicesIn(field).map((one) => ({ ...one, cards: [] }));
  const none = { key: null, name: null, color: 'GRAY', cards: [] };
  for (const card of cards) {
    const value = valueOf(card, field);
    let group = value ? groups.find(({ key }) => key === value.key) : none;
    if (!group) groups.push((group = { key: value.key, name: value.text, color: 'GRAY', cards: [] }));
    group.cards.push(card);
  }
  return [none, ...groups].filter(({ cards, key }) => cards.length || (empty && key !== null));
}

/**
 * 時間の表に置く所。{ start, end }（日付）。どちらも無ければ null。
 * GitHub は、どの欄を始まりと終わりに使うかを教えないので、期間（イテレーション）の欄、無ければ、日付の欄を並び順に 2 つ使う
 */
export function spanOf(card, dates) {
  const found = dates.map((field) => valueOf(card, field)).filter((value) => value?.start);
  const long = found.find(({ start, end }) => start !== end);
  if (long) return { start: long.start, end: long.end };
  if (!found.length) return null;
  const days = found.slice(0, 2).map(({ start }) => start).sort();
  return { start: days[0], end: days.at(-1) };
}

/** 時間の表の、端から端まで。{ from, days, months: [{ at, name: 月の初めの日 }] } */
export function scaleOf(spans, today) {
  const all = [today, ...spans.flatMap(({ start, end }) => [start, end])].sort();
  const from = `${all[0].slice(0, 8)}01`;
  const days = Math.max(30, Math.round((Date.parse(all.at(-1)) - Date.parse(from)) / 86400000) + 14);
  const months = [];
  for (let at = 0; at < days; at++) {
    const day = later(from, at);
    if (day.endsWith('-01')) months.push({ at, day });
  }
  return { from, days, months };
}
export const daysFrom = (from, date) => Math.round((Date.parse(date) - Date.parse(from)) / 86400000);
