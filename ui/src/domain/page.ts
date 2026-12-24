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
}

/** ページが出した、alert・confirm・prompt。site は、出したサイト。usual は、入力の欄に初めから入れておくもの */
export interface Asking {
  question: 'alert' | 'confirm' | 'prompt';
  site: string;
  text: string;
  usual: string;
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
  return { tab, url: text(url), title: text(title), loading: false, progress: 0, back: false, forward: false, problem: null, asking: null };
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
