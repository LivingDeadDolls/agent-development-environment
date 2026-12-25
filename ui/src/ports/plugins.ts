import type { PageRow, Plugin, PluginChoice, PluginRow, SettingValue } from '../domain/plugin.ts';

/** プラグイン。失敗したら Message で reject する。 */
export interface PluginPort {
  /** project は、設定の値を聞くプロジェクト */
  list(project: number | null): Promise<Plugin[]>;
  /** 設定の選択肢。プラグインが調べ終わるまで待つ */
  choices(plugin: string, key: string, project: number | null): Promise<PluginChoice[]>;
  enable(plugin: string, on: boolean): Promise<void>;
  /** project が null なら、全体の設定 */
  set(plugin: string, key: string, value: SettingValue, project: number | null): Promise<void>;
  reset(plugin: string, key: string, project: number | null): Promise<void>;
  /** 設定の子ページの行 */
  pageRows(plugin: string, page: string): Promise<PageRow[]>;
  /** 子ページの操作をして、終わるまで待つ。row は行の値、text は打った文字 */
  act(plugin: string, page: string, action: string, row?: string, text?: string): Promise<void>;
  /** 子ページで待っている操作を、途中でやめる */
  cancelOnPage(plugin: string, page: string): Promise<void>;
  /** プラグインのコマンドを、そのタスクで動かす。終わるまで待つ */
  run(plugin: string, command: string, task: number, args: string[]): Promise<void>;
  /** サイドバーに出す行。task は、見ているタスク。スクリプトが終わるまで待つ */
  rows(plugin: string, task: number | null): Promise<PluginRow[]>;
  /** プラグインのフォルダを Finder で開く。null なら、プラグインを置くフォルダ */
  openFolder(plugin: string | null): Promise<void>;
}
