import type { Message } from './translate.ts';

/** アプリの中のブラウザーの、ページの今。形は crates/app-core/src/web.rs の Page */
export interface Page {
  /** タブの名前（`<タスク>.<ペイン>`） */
  tab: string;
  /** 何も開いていなければ空 */
  url: string;
  title: string;
  loading: boolean;
  /** 読み込みの進み（%） */
  progress: number;
  back: boolean;
  forward: boolean;
  /** 開けない理由 */
  problem: Message | null;
  /** ページが聞いていること。答えるまで、ページは止まっている */
  asking: Asking | null;
  /** 音を出しているか、消しているか */
  sound: boolean;
  muted: boolean;
  /** 拡大率（%）。サイトごとに覚える */
  zoom: number;
  /** 別のウィンドウに出している */
  apart: boolean;
  /** どこにも残さないタブ */
  private: boolean;
}

/** ダウンロード 1 つの今。percent は、大きさが分からなければ null */
export interface Saving {
  id: number;
  file: string;
  percent: number | null;
  now: 'going' | 'done' | 'failed' | 'stopped';
}

/** 見たページ。last は、最後に見た UNIX 時刻（秒） */
export interface Visit {
  url: string;
  title: string;
  count: number;
  last: number;
}

/** タスクのフォルダで動いているサーバー */
export interface Server {
  port: number;
  command: string;
}

/** ページの見え方。タブごとに、ペインの data の look に残る */
export interface Look {
  /** 画面の幅と高さ（ページの px）。null なら、タブの大きさ */
  size: [width: number, height: number] | null;
  /** スマートフォンとして開く */
  mobile: boolean;
  /** ページに伝える外観。system は、アプリに合わせる */
  scheme: 'system' | 'light' | 'dark';
}

/** 拡大・縮小で移る、割合（%） */
const ZOOMS = [25, 33, 50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300, 400, 500];
/** 次に大きい（小さい）割合。端なら、そのまま。 */
export const nextZoom = (now: number, larger: boolean): number => (larger ? ZOOMS.find((zoom) => zoom > now) : ZOOMS.findLast((zoom) => zoom < now)) ?? now;

/**
 * ページが聞いていること。alert・confirm・prompt のほかは、login（ユーザー名とパスワード）、app（別のアプリ text でリンク usual を開く）、
 * camera・microphone・both（カメラとマイク）。site は、聞いているサイト。usual は、入力の欄に初めから入れておくもの
 */
export interface Asking {
  /** 何番目に聞いたことか。答えに付ける */
  turn: number;
  question: 'alert' | 'confirm' | 'prompt' | 'login' | 'app' | 'camera' | 'microphone' | 'both';
  site: string;
  /** 許したことを覚えるときの、サイトの名前。空なら、覚えられない */
  origin: string;
  text: string;
  usual: string;
}

/** ページの中の要素。ref は番号、label は短い呼び方（button#go）、box は、見えている所の左上からの場所（ページの px） */
export interface Spot {
  ref: string;
  label: string;
  box: Box;
}

/** エージェントにしてほしいこと。change は直す、ask は答える */
export type NoteKind = 'change' | 'ask';

/** 要素に付けたメモ。形は crates/app-core/src/commands/page_notes.rs の Note */
export interface Note {
  id: number;
  text: string;
  kind: NoteKind;
  selector: string;
  label: string;
}

/** 頼みごとを許した（断った）サイト。allows は、頼みごとの名前 → 許したか */
export interface AllowedSite {
  site: string;
  allows: Record<string, boolean>;
}

/** リンクの先のページ。image は、画面に出せる URL */
export interface LinkPreview {
  title: string;
  detail: string;
  image: string | null;
}

/** 撮った画像。file は置いてある所で、url は画面に出すもの */
export interface Picture {
  file: string;
  url: string;
}

/** 画面の中の四角。左上から、画面の px で */
export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** ページを見せる穴。url は、まだ動いていないページが読み込むもの */
export interface Hole {
  task: number;
  pane: number;
  url: string;
  at: Box;
}

/** ペインの data に残してある、最後に見ていたページ。CLI からは何でも渡せるので、形を確かめる。 */
export function savedPage(tab: string, data: unknown): Page {
  const { url, title } = (data ?? {}) as Record<string, unknown>;
  const text = (value: unknown) => (typeof value === 'string' ? value : '');
  return { tab, url: text(url), title: text(title), loading: false, progress: 0, back: false, forward: false, problem: null, asking: null, sound: false, muted: false, zoom: 100, apart: false, private: profileOf(data) === 'private' };
}

/** ペインの data にある見え方。CLI からは何でも渡せるので、形を確かめる。 */
export function lookOf(data: unknown): Look {
  const { look } = (data ?? {}) as { look?: Partial<Look> | null };
  const size = Array.isArray(look?.size) && look.size.length === 2 && look.size.every((side) => side >= 100 && side <= 4000) ? look.size : null;
  return { size, mobile: look?.mobile === true, scheme: look?.scheme === 'light' || look?.scheme === 'dark' ? look.scheme : 'system' };
}

/** ペインの data にあるメモ。CLI からは何でも渡せるので、形を確かめる。 */
export function notesIn(data: unknown): Note[] {
  const { notes } = (data ?? {}) as { notes?: unknown };
  const isNote = (one: Partial<Note> | null): one is Note => typeof one?.id === 'number' && [one.text, one.selector, one.label].every((text) => typeof text === 'string');
  return Array.isArray(notes) ? notes.filter(isNote) : [];
}

/** 行き先を偽れる文字（見えないもの、並びを逆にするもの、空白） */
const DECEIVING = /[\s\p{Cc}\p{Cf}\p{Z}]/gu;

/** アドレスの欄に見せる URL。日本語などは、読める形にする。 */
export function shownAddress(url: string): string {
  let shown = url;
  try {
    // 「/」などは、decodeURI が残す。「%」（%25）は残さないので、残るようにする
    shown = decodeURI(url.replaceAll('%25', '%2525')).replace(DECEIVING, encodeURIComponent);
  } catch {
    // 文字として読めない並びが入っている
  }
  // 名前だけの URL の、最後の「/」
  return /^https?:\/\/[^/]+\/$/.test(shown) ? shown.slice(0, -1) : shown;
}

/** 打ったものに合う、見たページ。開いているページ（opened）を先に、よく見る順。どの言葉も、題か URL に入っているもの。 */
export function suggested(typed: string, visits: Visit[], opened: Pick<Page, 'url' | 'title'>[]): Pick<Visit, 'url' | 'title'>[] {
  const words = typed.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return [];
  const bare = (url: string) => url.replace(/^https?:\/\/(www\.)?/, '');
  const matches = ({ url, title }: Pick<Visit, 'url' | 'title'>) => words.every((word) => `${title} ${shownAddress(url)}`.toLowerCase().includes(word));
  // 打ち始めと同じホストのものを、先にする
  const starts = ({ url }: Pick<Visit, 'url'>) => Number(bare(url).toLowerCase().startsWith(bare(words[0]!)));
  const seen = visits.filter(matches).toSorted((a, b) => starts(b) - starts(a) || b.count - a.count || b.last - a.last);
  const all = [...opened.filter(({ url }) => url).filter(matches), ...seen];
  return all.filter(({ url }, i) => all.findIndex((other) => other.url === url) === i).slice(0, 8);
}

/** よく見るページ。同じサイトばかりにならないように、1 つのサイトから 2 つまで。 */
export function frequent(visits: Visit[]): Visit[] {
  const site = ({ url }: Visit) => /^https?:\/\/[^/]+/.exec(url)?.[0];
  return visits
    .toSorted((a, b) => b.count - a.count || b.last - a.last)
    .filter((visit, i, all) => all.slice(0, i).filter((other) => site(other) === site(visit)).length < 2)
    .slice(0, 10);
}

/** 見た日ごとに分ける。visits は、新しい順。 */
export function byDay(visits: Visit[]): Visit[][] {
  const days: Visit[][] = [];
  const day = ({ last }: Visit) => new Date(last * 1000).toDateString();
  for (const visit of visits) {
    const now = days.at(-1);
    if (now && day(now[0]!) === day(visit)) now.push(visit);
    else days.push([visit]);
  }
  return days;
}

/** ペインの data にある、プロファイルの ID。空なら、標準のもの。private は、どこにも残さない */
export function profileOf(data: unknown): string {
  const { profile } = (data ?? {}) as { profile?: unknown };
  return typeof profile === 'string' ? profile : '';
}

/** タブの名前。題が無ければ、サイトの名前。何も開いていなければ空。 */
export function pageName({ url, title }: Pick<Page, 'url' | 'title'>): string {
  return title.trim() || (/^https?:\/\/([^/]+)/.exec(url)?.[1] ?? url);
}

/** 穴の所だけを抜いた形（CSS の clip-path）。穴が無ければ、抜かない。 */
export function withoutHoles(holes: Box[]): string | undefined {
  if (!holes.length) return undefined;
  const far = 99999;
  const cut = holes.map(({ x, y, width, height }) => `M${x} ${y}h${width}v${height}h${-width}z`);
  return `path(evenodd, "M0 0h${far}v${far}h${-far}z${cut.join('')}")`;
}
