// 差分（patch）を、画面に並べる行にする。画面の部品を使わない

/**
 * patch の行。{ kind, old, new, text }。kind は same・added・removed・note（ファイルの終わりに改行が無い）・gap（見せていない所）。
 * gap は { from, count } を持つ。from は、見せていない所の、新しい側の始まりの行。count が null なら、終わりまで（長さは、読むまで分からない）
 */
export function rowsOf(patch, { whole = false } = {}) {
  const rows = [];
  let [before, after] = [0, 0];
  /** 前の塊の、次の行（新しい側） */
  let next = 1;
  for (const line of (patch ?? '').split('\n')) {
    const head = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@(.*)$/.exec(line);
    if (head) {
      [before, after] = [Number(head[1]), Number(head[3])];
      // 行が 1 つも無い側は、0 から始まると書いてある
      if (head[4] === '0') after++;
      if (head[2] === '0') before++;
      if (after > next) rows.push({ kind: 'gap', from: next, count: after - next, shift: before - after, text: head[5].trim() });
      continue;
    }
    if (line.startsWith('+')) rows.push({ kind: 'added', old: null, new: after++, text: line.slice(1) });
    else if (line.startsWith('-')) rows.push({ kind: 'removed', old: before++, new: null, text: line.slice(1) });
    else if (line.startsWith('\\')) rows.push({ kind: 'note', old: null, new: null, text: '' });
    else if (line.startsWith(' ') || line === '') {
      // 終わりの空の行は、行ではない
      if (line === '' && !before && !after) continue;
      rows.push({ kind: 'same', old: before++, new: after++, text: line.slice(1) });
    }
    next = after;
  }
  // 足しただけ・消しただけのファイルは、全部が見えている
  if (rows.length && !whole) rows.push({ kind: 'gap', from: next, count: null, shift: before - after, text: '' });
  return rows;
}

/** 見せていない所を、中身で埋める（far が付く）。lines は、新しい側のファイルの全部の行。最初の most 行だけにもできる */
export function fill(rows, gap, lines, most = Infinity) {
  const end = gap.count === null ? lines.length : gap.from + gap.count - 1;
  const last = Math.min(end, gap.from + most - 1);
  const found = [];
  for (let at = gap.from; at <= last; at++) found.push({ kind: 'same', old: at + gap.shift, new: at, text: lines[at - 1] ?? '', far: true });
  const rest = last < end ? [{ ...gap, from: last + 1, count: gap.count === null ? null : end - last }] : [];
  return rows.flatMap((row) => (row === gap ? [...found, ...rest] : [row]));
}

/** その側の、行の番号。無ければ null */
const lineOf = (row, side) => row[side === 'LEFT' ? 'old' : 'new'] ?? null;

/** 2 つの行の間が、差分に続けて出ているか。離れた所をまとめたコメントは、GitHub が受け付けない */
export function spans(rows, side, start, end) {
  const [first, last] = [start, end].map((line) => rows.findIndex((row) => lineOf(row, side) === line));
  return first >= 0 && last > first && rows.slice(first, last + 1).every(({ kind, far }) => kind !== 'gap' && !far);
}

/** 行の番号 → 文 */
const textsOf = (rows, side) => new Map(rows.filter((row) => !row.far && row.kind !== 'gap' && row.kind !== 'note' && lineOf(row, side) !== null).map((row) => [lineOf(row, side), row.text]));
const NEAR = [-2, -1, 1, 2];
/** 差分の中の、その行の文と、前後 2 行ずつの文と、同じ文がほかに無いか { text, near, alone }。新しい版で、同じ所を見つけるのに使う。差分に無ければ null */
export function markOf(rows, { side, line }) {
  const texts = textsOf(rows, side);
  if (!texts.has(line)) return null;
  const text = texts.get(line);
  return { text, near: NEAR.map((by) => texts.get(line + by) ?? null), alone: [...texts.values()].filter((other) => other === text).length === 1 };
}

/**
 * 新しい版の差分に、書きかけのコメントの行を合わせる。同じ文の行のうち、前後もいちばん合うもの。
 * 1 つに決まらないか、前後の半分も合わなければ lost を付ける（「return null;」や「}」のように、どこにでもある文で、違う行に付けてしまわないように）。
 * 前後が合わなくてもよいのは、どちらの版にも 1 つしか無い、見分けの付く文だけ
 */
export function follow(draft, rows) {
  if (!draft.line) return draft;
  const texts = textsOf(rows, draft.side);
  const near = NEAR.map((by, i) => [by, draft.near?.[i]]).filter(([, text]) => typeof text === 'string' && text.trim());
  const found = [...texts].filter(([, text]) => text === draft.text).map(([line]) => ({ line, same: near.filter(([by, text]) => texts.get(line + by) === text).length }));
  const most = Math.max(...found.map(({ same }) => same));
  const best = found.filter(({ same }) => same === most);
  const clear = draft.alone && found.length === 1 && draft.text.replace(/[^\p{L}\p{N}]/gu, '').length >= 12;
  if (best.length !== 1 || (!clear && (!near.length || most * 2 < near.length))) return { ...draft, lost: true };
  const [{ line }] = best;
  const start = draft.start && draft.start + line - draft.line;
  return { ...draft, lost: false, line, start: start && spans(rows, draft.side, start, line) ? start : null };
}

/** 左右に並べる組。[消した側, 足した側]。続いた消した行と足した行を、上から順に組にする */
export function pairsOf(rows) {
  const pairs = [];
  let [removed, added] = [[], []];
  const flush = () => {
    for (let i = 0; i < Math.max(removed.length, added.length); i++) pairs.push([removed[i] ?? null, added[i] ?? null]);
    [removed, added] = [[], []];
  };
  for (const row of rows) {
    if (row.kind === 'removed') {
      if (added.length) flush();
      removed.push(row);
    } else if (row.kind === 'added') added.push(row);
    else {
      flush();
      pairs.push([row, row]);
    }
  }
  flush();
  return pairs;
}

/** 1 行の中で変わった所。[前と同じ頭, 変わった所, 前と同じ終わり]。組の無い行や、ほとんど違う行は、変わった所を示さない */
export function changedIn(text, other) {
  if (other === undefined || text === other) return [text, '', ''];
  let head = 0;
  const least = Math.min(text.length, other.length);
  while (head < least && text[head] === other[head]) head++;
  let tail = 0;
  while (tail < least - head && text.at(-1 - tail) === other.at(-1 - tail)) tail++;
  // 絵文字などの、2 つで 1 文字のものの間で切らない
  if (head && /[\ud800-\udbff]/.test(text[head - 1])) head--;
  if (tail && /[\udc00-\udfff]/.test(text[text.length - tail])) tail--;
  const middle = text.slice(head, text.length - tail);
  if (middle.trim().length > (text.trim().length * 2) / 3) return [text, '', ''];
  return [text.slice(0, head), middle, text.slice(text.length - tail)];
}

/** 行の組（消した行 → 足した行、その逆）。1 行の中で変わった所を示すのに使う */
export function matesOf(rows) {
  const mates = new Map();
  for (const [left, right] of pairsOf(rows)) {
    if (left?.kind !== 'removed' || right?.kind !== 'added') continue;
    mates.set(left, right.text);
    mates.set(right, left.text);
  }
  return mates;
}

/** 変わった行の種類。数を、コード・試験・生成したもの・文書に分けて見せる */
export function sortOf(path) {
  if (/(^|\/)(package-lock\.json|pnpm-lock\.yaml|yarn\.lock|bun\.lockb?|Cargo\.lock|go\.sum|poetry\.lock|uv\.lock|Gemfile\.lock|composer\.lock)$|\.(min\.(js|css)|gen\.\w+|snap|pb\.go)$|(^|\/)(dist|vendor|node_modules|__generated__|generated)\//.test(path)) return 'made';
  if (/(^|\/)(tests?|__tests__|spec|e2e|__mocks__|fixtures)\/|[._-](test|spec)\.\w+$|_test\.\w+$|(^|\/)test_[^/]+$/.test(path)) return 'test';
  if (/\.(md|mdx|rst|adoc|txt)$|(^|\/)(docs?|LICENSE|CHANGELOG)(\/|$|\.)/i.test(path)) return 'doc';
  return 'code';
}

/** 種類ごとの、足した行と消した行の数。無い種類は出さない */
export function breakdown(files) {
  const found = {};
  for (const { filename, additions, deletions } of files) {
    const one = (found[sortOf(filename)] ??= { additions: 0, deletions: 0, files: 0 });
    one.additions += additions;
    one.deletions += deletions;
    one.files++;
  }
  // 名前を変えただけのものや、画像は、行の数が無い
  return ['code', 'test', 'doc', 'made'].filter((sort) => found[sort]?.additions || found[sort]?.deletions).map((sort) => ({ sort, ...found[sort] }));
}
