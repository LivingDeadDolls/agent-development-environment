import type { Status } from '../domain/layout.ts';
import type { MessageTable } from '../domain/translate.ts';

/** メニューから届く操作。名前は apps/desktop/src/menu.rs と同じ */
export type MenuCommand = 'settings' | 'tab-new' | 'pane-close' | 'tab-next' | 'tab-previous' | 'find' | 'split-right' | 'split-down' | 'pane-zoom' | 'pane-equalize' | 'terminals';

/** 画面の外（CLI など）からの頼みで変わったもの。icon は、一覧に出すプロジェクトの画像。show は、そのタスクを画面に出す。project は、タスクの無いプロジェクトを選ぶ。形は crates/app-core/src/commands.rs の Change */
export type Change = { kind: 'board' } | { kind: 'icon'; project: number } | { kind: 'config' } | { kind: 'layout'; task: number } | { kind: 'show'; task: number } | { kind: 'project'; project: number };

/** このアプリの外のターミナルで使うための、コマンドのリンク。形は crates/app-core/src/outside.rs の CommandLink */
export interface CommandLink {
  /** 置く所 */
  path: string;
  /** もう置いてある */
  ready: boolean;
  /** 別のものがあるので、置けない */
  taken: boolean;
}

/** 中のプログラムの状態か、CLI から出した知らせ。形は crates/app-core/src/notices.rs の Notice */
export interface Notice {
  /** 同じものは、新しいものに替わる。openNotice に渡す */
  id: string;
  /** 中のプログラムの状態。CLI から出したものなら null */
  status: Status | null;
  /** CLI から出したもののタイトル。状態の知らせなら空 */
  title: string;
  project: string;
  task: string;
  /** 空のことがある */
  detail: string;
}

/** アプリそのものとやりとりする口。 */
export interface HostPort {
  /** 今の設定の言語の、文言の表 */
  messages(): Promise<MessageTable>;
  /** アプリの版 */
  version(): Promise<string>;
  /** 予期しないエラーを、調べるための記録に残す。失敗しても reject しない */
  logError(message: string): Promise<void>;
  /** メニュー（とそのキー）で選ばれた操作を受け取る。返した口で外す */
  onMenu(act: (command: MenuCommand) => void): () => void;
  /** 画面の外から変わったものを受け取る。返した口で外す */
  onChange(act: (change: Change) => void): () => void;
  /** アプリの中に出す知らせを受け取る。返した口で外す */
  onNotice(act: (notice: Notice) => void): () => void;
  /** macOS の通知が押された。続けて、そのタブかタスクを出す変更が onChange に届く。返した口で外す */
  onNoticeOpened(act: () => void): () => void;
  /** 知らせのタブかタスクを画面に出す。もう無ければ Message で reject する */
  openNotice(id: string): Promise<void>;
  /** 通知の許可を変える、システム設定の画面を開く */
  openNoticeSettings(): void;
  /** 外のターミナルのためのリンクの、今の様子 */
  commandLink(): Promise<CommandLink>;
  /** 置くか、外す。macOS がパスワードを聞くことがある。取りやめたら、変わらない様子を返す。失敗したら Message で reject する */
  setCommandLink(on: boolean): Promise<CommandLink>;
  /** クリップボードに文字を入れる */
  copy(text: string): void;
  /** フォーカスのある所に、クリップボードの中身を貼り付ける（paste の出来事が届く） */
  paste(): void;
  /** Finder などから落とされたファイルの絶対パスと、落ちた所を受け取る。返した口で外す */
  onDrop(act: (paths: string[], x: number, y: number) => void): () => void;
}
