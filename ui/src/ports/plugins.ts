import type { Names } from '../domain/workspace.ts';
import type { Importable, PageRow, Plugin, PluginChoice, SettingGroup, SettingValue } from '../domain/plugin.ts';

/** プラグイン。失敗したら Message で reject する。 */
export interface PluginPort {
  /** project は、設定の値を聞くプロジェクト */
  list(project: number | null): Promise<Plugin[]>;
  /** 設定の選択肢。プラグインが調べ終わるまで待つ。settings は、保存せずに、その値になっているものとして聞くとき */
  choices(plugin: string, key: string, project: number | null, settings?: Record<string, string>): Promise<PluginChoice[]>;
  enable(plugin: string, on: boolean): Promise<void>;
  /** project が null なら、全体の設定 */
  set(plugin: string, key: string, value: SettingValue, project: number | null): Promise<void>;
  reset(plugin: string, key: string, project: number | null): Promise<void>;
  /** セットの全項目を一度に保存する。set が null なら、まとめて全体の設定に戻す */
  setGroup(plugin: string, group: SettingGroup, set: number | null, project: number | null): Promise<void>;
  /** 設定の子ページの行 */
  rows(plugin: string, page: string): Promise<PageRow[]>;
  /** 子ページの操作をして、終わるまで待つ。row は行の値、text は打った文字 */
  act(plugin: string, page: string, action: string, row?: string, text?: string): Promise<void>;
  /** 子ページで待っている操作を、途中でやめる */
  cancelOnPage(plugin: string, page: string): Promise<void>;
  /** 新しいタスクの名前を生成できるもの（設定でオフにしたものは除く） */
  namers(project: number): Promise<string[]>;
  /** タスクの名前から、ワークツリー名とブランチ名を付けてもらう。終わるまで待つ */
  generateNames(project: number, plugin: string, title: string): Promise<Names>;
  /** 新しいタスクに取り込めるもの。words が空なら、新しいもの */
  importables(project: number, plugin: string, words: string): Promise<Importable[]>;
  /** 取り込んだものを、できたタスクに紐付ける */
  linkImport(task: number, plugin: string, one: Importable): Promise<void>;
  /** プラグインのコマンドを、そのタスク（開いていなければ null）で動かす。終わるまで待ち、出力を返す（無ければ null） */
  run(plugin: string, command: string, task: number | null, args: string[]): Promise<string | null>;
  /** `run` と同じことを、そのプラグインのページから頼まれたものとしてする。ページからだけ動かせるコマンド（page_only）も動く */
  runFromPage(plugin: string, command: string, task: number, args: string[]): Promise<string | null>;
  /** プラグインのフォルダを Finder で開く。null なら、プラグインを置くフォルダ */
  openFolder(plugin: string | null): Promise<void>;
}
