import type { MessageLayer } from '../domain/translate.ts';

/** メニューから届く操作。名前は apps/desktop/src/menu.rs と同じ */
export type MenuCommand = 'settings' | 'tab-new' | 'pane-close' | 'find' | 'pane-zoom' | 'pane-equalize' | 'terminals';

/** 画面の外（CLI など）からの頼みで変わったもの。show は、そのタスクを画面に出す。形は crates/app-core/src/commands.rs の Change */
export type Change = { kind: 'board' } | { kind: 'config' } | { kind: 'layout'; task: number } | { kind: 'show'; task: number };

/** アプリそのものとやりとりする口。 */
export interface HostPort {
  /** 引く順に並んだ文言の表（1 つ以上） */
  messageLayers(): Promise<MessageLayer[]>;
  /** アプリの版 */
  version(): Promise<string>;
  /** 予期しないエラーを、調べるための記録に残す。失敗しても reject しない */
  logError(message: string): Promise<void>;
  /** メニュー（とそのキー）で選ばれた操作を受け取る。返した口で外す */
  onMenu(act: (command: MenuCommand) => void): () => void;
  /** 画面の外から変わったものを受け取る。返した口で外す */
  onChange(act: (change: Change) => void): () => void;
  /** クリップボードに文字を入れる */
  copy(text: string): void;
  /** フォーカスのある所に、クリップボードの中身を貼り付ける（paste の出来事が届く） */
  paste(): void;
  /** Finder などから落とされたファイルの絶対パスと、落ちた所を受け取る。返した口で外す */
  onDrop(act: (paths: string[], x: number, y: number) => void): () => void;
}
