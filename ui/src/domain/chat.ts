/** エージェントとの会話。形は crates/chat/src/model.rs と同じ。 */
export interface View {
  /** 相手のプラグイン */
  agent: string;
  /** 会話の名前。まだ付いていなければ空 */
  title: string;
  phase: Phase;
  /** 今の往復が始まった時刻（UNIX 秒） */
  since: number | null;
  /** エージェントが選ばせるもの（モデル、権限モードなど） */
  options: Choice[];
  /** 順番を待っている指示 */
  queue: Waiting[];
  /** 利用者が直している、待っている指示 */
  held: number | null;
  /** 答えを待っているもの（やり取りの中の番号） */
  asks: number[];
  problem: Problem | null;
  can: Can;
  /** 分岐する前の会話 */
  origin: number | null;
  /** 会話が使っている長さ。知らされていなければ null */
  usage: Usage | null;
}

/** 会話が使っている長さと、使える長さ（トークン） */
export interface Usage {
  used: number;
  size: number;
  /** ここまでの費用。知らせない相手なら null */
  cost: Cost | null;
}

export interface Cost {
  amount: number;
  /** 通貨（USD など） */
  currency: string;
}

/** トークンの数。千の単位で、1 より小さくはしない */
export const tokensText = (tokens: number): string => (tokens < 1e6 ? `${Math.max(1, Math.round(tokens / 1000))}K` : `${Number((tokens / 1e6).toFixed(1))}M`);

/** 通貨の書き方で。通貨の名前でないものは、そのまま後ろに付ける */
export function costText({ amount, currency }: Cost, locale: string): string {
  try {
    return new Intl.NumberFormat(locale || undefined, { style: 'currency', currency }).format(amount);
  } catch {
    return `${Number(amount.toFixed(2))} ${currency}`;
  }
}

/** エージェントにできること */
export interface Can {
  /** 作業の途中で、指示を渡せる */
  steer: boolean;
  /** 会話を写して、別の会話を始められる */
  fork: boolean;
  /** 会話を要約して、短くできる */
  compact: boolean;
}

/** idle は、エージェントが動いていない（指示を送ると起動する）。stopping は、止めるように頼んで、終わるのを待っている */
export type Phase = 'idle' | 'starting' | 'ready' | 'working' | 'stopping';

export interface Waiting {
  id: number;
  text: string;
}

export interface Choice {
  id: string;
  name: string;
  detail: string;
  /** mode・model・thought_level など。分からなければ空 */
  category: string;
  value: string | boolean;
  /** オンとオフなら空 */
  picks: Pick[];
}

export interface Pick {
  value: string;
  name: string;
  detail: string;
}

/** エージェントを始められなかったか、途中で終わった理由。detail は、エージェントが出した説明 */
export interface Problem {
  kind: 'failed' | 'setup' | 'auth' | 'version';
  detail: string;
}

/** やり取りに並ぶもの */
export type Item =
  /** steered は、作業の途中で渡したもの */
  | { type: 'user'; text: string; steered?: boolean }
  | { type: 'agent' | 'thought'; text: string }
  | ({ type: 'tool' } & Tool)
  | { type: 'plan'; steps: Step[] }
  | ({ type: 'permission' } & Permission)
  | ({ type: 'question' } & Question)
  | { type: 'notice'; severity: string; title: string; detail: string }
  /** アプリからの知らせ。fresh は、前のやり取りを引き継げなかった。unset は、選んであった値（name と value）にできなかった。cleared は、利用者がエージェントの記憶を消した */
  | { type: 'note'; note: 'fresh' | 'unset' | 'cleared'; name: string; value: string }
  | ({ type: 'compaction' } & Compaction)
  /** エージェントが返事として出した画像。中身は detail で読む */
  | { type: 'image'; mime: string }
  /** spot があれば、ここまでを写して分岐できる */
  | { type: 'end'; result: 'done' | 'stopped' | 'limit' | 'refused' | 'failed' | 'closed'; seconds: number; detail: string; spot?: object };

export interface Numbered {
  number: number;
  item: Item;
}

export type Progress = 'pending' | 'in_progress' | 'completed' | 'failed' | 'cancelled';

export interface Tool {
  title: string;
  /** read・edit・delete・move・search・execute・think・fetch・switch_mode・other */
  kind: string;
  progress: Progress;
  places: Place[];
}

export interface Place {
  path: string;
  line: number | null;
}

/** 道具の呼び出しの中身 */
export interface Detail {
  content: Content[];
  /** 動かしたコマンドの出力 */
  log: string;
  input: unknown;
  output: unknown;
}

/** image の data は base64 */
export type Content = { type: 'text'; text: string } | { type: 'diff'; path: string; old: string | null; new: string } | { type: 'image'; mime: string; data: string } | { type: 'other'; kind: string };

/** 会話の要約（圧縮）。before と after は、会話の長さ（トークン） */
export interface Compaction {
  progress: Progress;
  /** Markdown。見せてもらえなければ空 */
  summary: string;
  error: string;
  before: number | null;
  after: number | null;
}

export interface Step {
  text: string;
  progress: Progress;
}

export interface Permission {
  /** どの呼び出しのことか（やり取りの中の番号） */
  tool: number;
  options: Allow[];
  /** 選んだもの。答えを待っているか、答えずに終わったら null */
  answer: string | null;
}

export interface Allow {
  id: string;
  name: string;
  /** allow_once・allow_always・reject_once・reject_always */
  kind: string;
}

export interface Question {
  message: string;
  fields: Field[];
  /** 答え。答えないことにしたら空。答えを待っているか、答えずに終わったら null */
  answer: Answers | null;
}

export type Answers = Record<string, unknown>;

export interface Field {
  key: string;
  title: string;
  detail: string;
  required: boolean;
  kind: 'text' | 'number' | 'integer' | 'switch' | 'one' | 'many';
  picks: Pick[];
  default: unknown;
}

/** 会話から届くもの。start は、付いたときに必ず最初に届く */
export type Change = { start: { view: View; items: Numbered[] } } | { view: View } | { item: Numbered } | { text: { number: number; text: string } };

/** 保存してある会話。形は CLI の chat.list と同じ（crates/app-core/src/commands/chats.rs） */
export interface Listed {
  chat: number;
  task: number;
  /** 出ているタブ。閉じていれば null */
  tab: string | null;
  agent: string;
  title: string;
  /** 最後に動いた時刻（UNIX 秒）。まだ何も話していなければ 0 */
  updated: number;
}

/** 作業をまとめるときの分け方。アイコンと数で見せる */
export type Work = 'execute' | 'edit' | 'read' | 'search' | 'other';
const WORKS: Record<string, Work> = { execute: 'execute', edit: 'edit', delete: 'edit', move: 'edit', read: 'read', search: 'search', fetch: 'search' };
export const workOf = (kind: string): Work => WORKS[kind] ?? 'other';

/** 道具の題。全体を囲む ` だけを外す。中のものは、コマンドの一部かもしれないので残す */
export const titleOf = (title: string): string => title.replace(/^`([^`]*)`$/, '$1');

/** 道具に渡したもののうち、題と中身に、まだ出ていないもの。無ければ null。許可の前に、全部を見せるため */
export function unseen({ content, input }: Detail, title: string): unknown {
  const shown = [title, titleOf(title), ...content.flatMap((one) => (one.type === 'text' ? [one.text] : one.type === 'diff' ? [one.path, one.old, one.new] : []))];
  if (!input || typeof input !== 'object' || Array.isArray(input)) return shown.includes(input as string) ? null : (input ?? null);
  const left = Object.entries(input).filter(([, value]) => !shown.includes(value));
  return left.length ? Object.fromEntries(left) : null;
}

/** 終わったか、止められた */
export const isOver = (progress: Progress): boolean => progress !== 'pending' && progress !== 'in_progress';

/** 画面に並べる 1 つ。続けて行った作業（考えた内容、道具の呼び出しなど）は、1 つにまとめる */
export type Row<E> = { key: number; entry: E } | { key: number; work: E[] };

/** 作業のまとまりに入れるもの。答えを待っている確認は、入力欄の上に出すので、ここには並べない */
const FOLDED = new Set<Item['type']>(['thought', 'tool', 'plan', 'permission', 'question']);

/** before は、前に並べたもの。変わっていない行は、同じものを返す（1 つ増えるたびに、長い会話の全部を描き直さないように）。 */
export function rowsOf<E extends { number: number; item: Item }>(entries: E[], before: Row<E>[] = []): Row<E>[] {
  const rows: Row<E>[] = [];
  for (const entry of entries) {
    const last = rows.at(-1);
    if (!FOLDED.has(entry.item.type)) rows.push({ key: entry.number, entry });
    else if (last && 'work' in last) last.work.push(entry);
    else rows.push({ key: entry.number, work: [entry] });
  }
  const known = new Map(before.map((row) => [row.key, row]));
  return rows.map((row) => {
    const old = known.get(row.key);
    return old && same(contentOf(old), contentOf(row)) ? old : row;
  });
}
const contentOf = <E>(row: Row<E>): E[] => ('work' in row ? row.work : [row.entry]);
const same = <E>(a: E[], b: E[]): boolean => a.length === b.length && a.every((one, i) => one === b[i]);

/** 種類ごとの数。並びは、いつも同じ */
export function countWorks(items: Item[]): [work: Work, count: number][] {
  const works = items.flatMap((item) => (item.type === 'tool' ? [workOf(item.kind)] : []));
  return (['execute', 'edit', 'read', 'search', 'other'] as Work[]).map((work): [Work, number] => [work, works.filter((one) => one === work).length]).filter(([, count]) => count > 0);
}
