import type { Status } from '../domain/layout.ts';
import type { MessageTable } from '../domain/translate.ts';

/** メニューから届く操作。名前は apps/desktop/src/menu.rs と同じ */
export type MenuCommand = 'settings' | 'tab-new' | 'pane-close' | 'tab-next' | 'tab-previous' | 'find' | 'split-right' | 'split-down' | 'pane-zoom' | 'pane-equalize' | 'panel' | 'panel-files' | 'panel-search' | 'file-open' | 'file-save' | 'terminals';

/** 画面の外（CLI など）からの頼みで変わったもの。icon は、一覧に出すプロジェクトの画像。show は、そのタスクを画面に出す。形は crates/app-core/src/commands.rs の Change */
export type Change = { kind: 'board' } | { kind: 'icon'; project: number } | { kind: 'config' } | { kind: 'layout'; task: number } | { kind: 'show'; task: number } | { kind: 'panel' };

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
  /** クリップボードに文字を入れる */
  copy(text: string): void;
  /** フォーカスのある所に、クリップボードの中身を貼り付ける（paste の出来事が届く） */
  paste(): void;
  /** クリップボードに、ファイルそのもの（絶対パス）を入れる */
  copyFiles(files: string[]): void;
  /** クリップボードに入っているファイルの、絶対パス。無ければ空 */
  pastedFiles(): Promise<string[]>;
  /** ファイル（絶対パス）を、ほかのアプリへも渡せるドラッグを始める。マウスを押している間に呼ぶ。このアプリの上で離すと、onDrop に届く */
  dragFiles(files: string[]): void;
  /** ファイルを持ったマウスが、窓の上のどこにいるかを受け取る。窓から出たら null。離したら、onDrop だけが届く。返した口で外す */
  onDrag(act: (at: { x: number; y: number } | null) => void): () => void;
  /** Finder などから落とされたファイルの絶対パスと、落ちた所を受け取る。返した口で外す */
  onDrop(act: (paths: string[], x: number, y: number) => void): () => void;
}
