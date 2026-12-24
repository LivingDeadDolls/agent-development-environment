import type { Recipient } from '../domain/review.ts';
import type { AllowedSite, Box, Hole, LinkPreview, Look, NoteKind, Page, Picture, Saving, Server, Visit } from '../domain/page.ts';

/** ページで起きたこと。focus は、キーボードを受け取るページが替わった（null なら、画面）。acted は、CLI が操作した（at は、ページの中の場所）。hover は、マウスを乗せたリンクの行き先。saving は、ダウンロードの進み。gone は、閉じたか、休ませた。形は crates/app-core/src/web.rs の PageNews */
export type PageNews = ({ kind: 'state' } & Page) | { kind: 'focus'; tab: string | null } | { kind: 'acted'; tab: string; at: [number, number] | null } | { kind: 'hover'; tab: string; link: string | null } | ({ kind: 'saving' } & Saving) | { kind: 'gone'; tab: string };

/** ページにさせること。outside は、既定のブラウザーで開く。trust は、証明書を確かめずに開く。apart は、別のウィンドウに出す（戻すのは together） */
export type PageAct = 'back' | 'forward' | 'reload' | 'stop' | 'mute' | 'unmute' | 'devtools' | 'print' | 'outside' | 'trust' | 'apart' | 'together';

/** アプリの中のブラウザー。ページは画面の下に敷いてあり、画面の、何も塗っていない所から見える。 */
export interface PagePort {
  /** 全部のタスクの、ブラウザーのタブ。失敗したら Message で reject する。下の 3 つも同じ */
  list(): Promise<Page[]>;
  /** そのタブで、打たれた URL か言葉のページを開く */
  go(tab: string, typed: string): Promise<void>;
  /** fresh は、キャッシュを使わない（reload だけ） */
  act(tab: string, act: PageAct, fresh?: boolean): Promise<void>;
  /** ページが turn 番目に聞いたことに答える。text は、入力の欄に入れたもの（login なら、ユーザー名とパスワードを改行でつないだもの）。always なら、次から聞かない */
  answer(tab: string, turn: number, yes: boolean, text: string, always: boolean): Promise<void>;
  /** 穴にページを置き、穴の無いページは隠す。over は、穴の上に出している部品。covered は、ダイアログやメニューを出している間 */
  place(holes: Hole[], over: Box[], covered: boolean): void;
  /** キーボードを、そのタブのページに渡す。null なら、画面に戻す */
  focus(tab: string | null): void;
  /** 画面の大きさ（幅x高さか、full） */
  size(tab: string, size: string, mobile: boolean): Promise<void>;
  scheme(tab: string, scheme: Look['scheme']): Promise<void>;
  zoom(tab: string, percent: number): Promise<void>;
  /** ページの中の道具を呼ぶ。名前と引数は crates/adapter-webkit/src/kit.js の最後の一覧。失敗したら Message で reject する。下も同じ */
  tool<T>(tab: string, name: string, args: unknown[]): Promise<T>;
  /** 要素の、エージェント向けの説明。target は、番号（e12）か CSS のセレクター */
  inspect(tab: string, target: string): Promise<string>;
  note(tab: string, target: string, text: string, kind: NoteKind): Promise<void>;
  unnote(tab: string, note: number): Promise<void>;
  /** メモの全部を、エージェントに渡すのと同じ文で */
  notes(tab: string): Promise<string | null>;
  /** メモと、添えるもの（text と、画像の file）を渡す。渡したメモは消える */
  give(tab: string, to: Recipient, text: string, file: string | null): Promise<void>;
  /** 見えている所か、その中の area（ページの px）を撮る */
  shoot(tab: string, area: Box | null): Promise<Picture>;
  /** 書き込んだ画像を置く */
  keepPicture(png: Blob): Promise<Picture>;
  /** 新しいタブで開き、その名前を返す。beside は、横に分けるタブ。profile は、無ければ、設定したもの */
  open(task: number, url: string, beside: string | null, profile?: string): Promise<string>;
  /** 新しい順 */
  history(): Promise<Visit[]>;
  /** since（UNIX 時刻の秒）から後に見たものの記録を消す */
  forgetHistory(since: number): Promise<void>;
  servers(task: number): Promise<Server[]>;
  downloads(): Promise<Saving[]>;
  /** forget は、一覧から消すだけで、ファイルは残す */
  download(act: 'stop' | 'open' | 'reveal' | 'forget', id: number): Promise<void>;
  /** リンクの先のページ。設定でオフにしてあるか、分からなければ null */
  preview(url: string): Promise<LinkPreview | null>;
  /** 動画の 1 コマ（画像の URL） */
  frame(tab: string): Promise<string>;
  /** 録ったものを置いて、その場所を返す */
  keepRecording(movie: Blob): Promise<string>;
  /** Cookie などを分けた、プロファイル。変わったものは、設定として届く */
  addProfile(name: string): Promise<void>;
  renameProfile(profile: string, name: string): Promise<void>;
  /** 中の Cookie なども消える */
  removeProfile(profile: string): Promise<void>;
  /** プロジェクトだけの、新しいタブのプロファイルと、CLI からの操作を許すか。null なら、全体と同じ */
  setOwn(project: number, item: 'profile' | 'automation', value: string | boolean | null): Promise<void>;
  /** Cookie とサイトのデータを消す。空なら、標準のプロファイル */
  clear(profile: string): Promise<void>;
  sites(): Promise<AllowedSite[]>;
  /** 許したことを忘れて、次に頼まれたときに、また聞く */
  forgetSite(site: string): Promise<void>;
  /** 返した口で外す */
  onNews(act: (news: PageNews) => void): () => void;
}
