import type { Attachment, Command, Takes } from './draft.ts';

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
  /** 受け取れるもの。まだ分からなければ null */
  takes: Takes | null;
  /** 書きかけの指示に付けたもの */
  attachments: Attachment[];
  /** 順番を待っている指示 */
  queue: Waiting[];
  /** 利用者が直している、待っている指示 */
  held: number | null;
  /** 答えを待っているもの（やり取りの中の番号） */
  asks: number[];
  /** エージェントが頼んでいる、秘密の値 */
  secrets: SecretAsk[];
  /** 次の指示の候補。無ければ空 */
  suggestion: string;
  /** 取っておいた書きかけの、名前。後に置いたものが、後ろ */
  shelf: string[];
  /** そのうち、サブエージェントの中のものの中身。許可なら、頼まれた道具も。会話そのもののやり取りには出ない */
  asked: Numbered[];
  /** 動いているサブエージェント */
  subagents: Numbered[];
  problem: Problem | null;
  can: Can;
  /** 分岐する前か、引き継ぐ前の会話 */
  origin: number | null;
  /** origin から、どう始めたか。fork は、やり取りごと写した。handed は、要点だけを引き継いだ。side は、横での質問 */
  born: 'fork' | 'handed' | 'side';
  /** 最後に戻したのを、元に戻せる */
  undo: boolean;
  /** 今の作業が終わったら替わる相手（プラグイン） */
  next: string | null;
  /** 次の指示に、これまでの要点が付く */
  briefing: boolean;
  /** 契約の枠を使い切っている */
  quota: Quota | null;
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

/** 契約の枠を使い切ったこと。時刻は UNIX 秒 */
export interface Quota {
  /** 枠が戻る時刻。分からなければ null */
  resets: number | null;
  tries: number;
  /** 戻ったら続けるように決めてある */
  auto: boolean;
  /** 自動で続ける時刻 */
  retry: number | null;
}

/** 1 往復で、エージェントが変えたもの。from と to.tree は、作業フォルダの様子の記録（差分で比べる両側） */
export interface Worked {
  from: string;
  to: { tree: string };
  /** 変わったファイルと、足した行・消した行の数 */
  files: number;
  added: number;
  deleted: number;
}

/** 会話を戻すと変わるもの */
export interface Plan {
  files: Planned[];
  /** この様子を見て決めた、という印。戻すときに渡す */
  seen: string;
  /** 戻す範囲で、コミットかブランチが動いた。それは戻さない */
  committed: boolean;
}

export interface Planned {
  path: string;
  /** 戻す前と比べて、今どうなっているか（added なら、戻すと消える）。unsaved は、中身を残していない */
  how: 'added' | 'changed' | 'deleted' | 'unsaved';
  /** 会話の外でも変わったか、エージェントが変えたのではないもの */
  outside: boolean;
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

export interface SecretAsk {
  id: number;
  name: string;
  /** 何に使うか。無ければ空 */
  detail: string;
}

/** idle は、エージェントが動いていない（指示を送ると起動する）。stopping は、止めるように頼んで、終わるのを待っている */
export type Phase = 'idle' | 'starting' | 'ready' | 'working' | 'stopping';

/** 指示の渡し方。どちらも無ければ、作業の途中なら順番を待つ */
export interface Way {
  /** 作業の途中でも、すぐに渡す（できるのは can.steer の相手だけ） */
  now?: boolean;
  /** 許可の確認（やり取りの番号）を断り、代わりに伝える */
  instead?: number;
}

export interface Waiting {
  id: number;
  text: string;
  attachments: Attachment[];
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
  /** steered は、作業の途中で渡したもの。spot があれば、この前まで戻れる */
  | { type: 'user'; text: string; attachments: Attachment[]; steered?: boolean; spot?: object }
  | { type: 'agent' | 'thought'; text: string }
  | ({ type: 'tool' } & Tool)
  | { type: 'plan'; steps: Step[] }
  | ({ type: 'permission' } & Permission)
  | ({ type: 'question' } & Question)
  | { type: 'notice'; severity: string; title: string; detail: string }
  /** アプリからの知らせ。fresh は、前のやり取りを引き継げなかった。unset は、選んであった値（name と value）にできなかった。cleared は、利用者がエージェントの記憶を消した。switched は、相手を name（プラグイン）に替えた。no_images と lost は、すぐ上の指示を送っていない（画像を受け取れない、添付を読めない） */
  | { type: 'note'; note: 'fresh' | 'unset' | 'cleared' | 'unrecorded' | 'switched' | 'no_images' | 'lost'; name: string; value: string }
  | ({ type: 'compaction' } & Compaction)
  /** エージェントが返事として出した画像。中身は detail で読む */
  | { type: 'image'; mime: string }
  | ({ type: 'subagent' } & Subagent)
  /** 会話を戻した。turns は、戻した往復の数 */
  | { type: 'rewound'; turns: number }
  /** spot があれば、ここまでを写して分岐できる */
  | { type: 'end'; result: 'done' | 'stopped' | 'limit' | 'refused' | 'quota' | 'failed' | 'closed'; seconds: number; detail: string; spot?: object; work?: Worked };

export interface Numbered {
  number: number;
  /** サブエージェントの中のものなら、そのサブエージェントの番号 */
  within?: number;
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

/** エージェントが作った、別のエージェント。中でのやり取りは、これの番号で読む */
export interface Subagent {
  /** 親が付けた名前と役割。空のことがある */
  title: string;
  detail: string;
  /** 分からなければ空 */
  model: string;
  /** pending なら、様子が分からない */
  progress: Progress;
  /** これだけを止められる */
  stoppable: boolean;
  /** 今の作業を始めた時刻（UNIX 秒） */
  since: number;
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

/** 会話から届くもの。start は、付いたときに必ず最初に届く。insert は、書きかけの指示に、外から足す文 */
export type Change =
  | { start: { view: View; items: Numbered[]; draft: string | null; commands: Command[] } }
  | { view: View }
  | { commands: Command[] }
  | { insert: string }
  | { item: Numbered }
  | { text: { number: number; text: string } };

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
  /** 送っていない指示がある */
  draft: boolean;
}

/** 作業をまとめるときの分け方。アイコンと数で見せる */
export type Work = 'execute' | 'edit' | 'read' | 'search' | 'agent' | 'other';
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
const FOLDED = new Set<Item['type']>(['thought', 'tool', 'plan', 'permission', 'question', 'subagent']);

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
  const works = items.flatMap((item): Work[] => (item.type === 'tool' ? [workOf(item.kind)] : item.type === 'subagent' ? ['agent'] : []));
  return (['execute', 'edit', 'read', 'search', 'agent', 'other'] as Work[]).map((work): [Work, number] => [work, works.filter((one) => one === work).length]).filter(([, count]) => count > 0);
}
