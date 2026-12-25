import type { Box, Hole, Page } from '../domain/page.ts';

/** ページで起きたこと。focus は、キーボードを受け取るページが替わった（null なら、画面）。形は crates/app-core/src/web.rs の PageNews */
export type PageNews = ({ kind: 'state' } & Page) | { kind: 'focus'; tab: string | null };

/** ページにさせること */
export type PageAct = 'back' | 'forward' | 'reload' | 'stop';

/** アプリの中のブラウザー。ページは画面の下に敷いてあり、画面の、何も塗っていない所から見える。 */
export interface PagePort {
  /** 全部のタスクの、ブラウザーのタブ。失敗したら Message で reject する。下の 4 つも同じ */
  list(): Promise<Page[]>;
  /** 打たれた URL か言葉のページを、新しいタブで、使っているタブの後ろに開く。返すのは、そのタブ */
  open(task: number, typed: string): Promise<string>;
  /** そのタブで、打たれた URL か言葉のページを開く */
  go(tab: string, typed: string): Promise<void>;
  /** fresh は、キャッシュを使わない（reload だけ） */
  act(tab: string, act: PageAct, fresh?: boolean): Promise<void>;
  /** ページが聞いていることに答える。text は、入力の欄に入れたもの */
  answer(tab: string, yes: boolean, text: string): Promise<void>;
  /** 穴にページを置き、穴の無いページは隠す。over は、穴の上に出している部品。covered は、ダイアログやメニューを出している間 */
  place(holes: Hole[], over: Box[], covered: boolean): void;
  /** キーボードを、そのタブのページに渡す。null なら、画面に戻す */
  focus(tab: string | null): void;
  /** 返した口で外す */
  onNews(act: (news: PageNews) => void): () => void;
}
