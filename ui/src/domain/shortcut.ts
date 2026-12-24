import type { Format, Message } from './translate.ts';

/** 画面に出す名前。文言の表の文か、プラグインの宣言に書いてあるもの。 */
export type Label = Message | string;
export const textOf = (format: Format, label: Label): string => (typeof label === 'string' ? label : format(label.key, label.args));

/** ショートカットを付けられる操作 1 つ。形は crates/app-core/src/shortcuts.rs */
export interface Shortcut {
  /** 標準の操作の名前か、`<プラグイン>.<コマンド>` */
  id: string;
  /** 見出し（メニューか、プラグインの名前） */
  group: Label;
  title: Label;
  /** 今のキー（⇧⌘D など） */
  keys: string | null;
  /** 設定に書いてある（標準に戻せる） */
  changed: boolean;
  /** 設定に書いてあるもの（無ければ、標準のもの）を使えない理由 */
  problem: Message | null;
}
