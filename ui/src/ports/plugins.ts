import type { Plugin, PluginCard, PluginChoice, PluginHit, PluginRow, SettingValue } from '../domain/plugin.ts';

/** プラグイン。失敗したら Message で reject する。 */
export interface PluginPort {
  /** project は、設定の値を聞くプロジェクト */
  list(project: number | null): Promise<Plugin[]>;
  /** 設定の選択肢。プラグインが調べ終わるまで待つ */
  choices(plugin: string, key: string, project: number | null): Promise<PluginChoice[]>;
  enable(plugin: string, on: boolean): Promise<void>;
  /** この Mac に入っているエージェントを、探し直す。変わったら、外からの変更として届く */
  look(): Promise<void>;
  /** project が null なら、全体の設定 */
  set(plugin: string, key: string, value: SettingValue, project: number | null): Promise<void>;
  reset(plugin: string, key: string, project: number | null): Promise<void>;
  /** プラグインのコマンドを、そのタスク（開いていなければ null）で動かす。終わるまで待ち、出力を返す（無ければ null） */
  run(plugin: string, command: string, task: number | null, args: string[]): Promise<string | null>;
  /** `run` と同じことを、そのプラグインのページから頼まれたものとしてする。ページからだけ動かせるコマンド（page_only）も動く */
  runFromPage(plugin: string, command: string, task: number, args: string[]): Promise<string | null>;
  /** how の書き方で、短い文を書いてもらう（設定で選んだもの） */
  write(how: string): Promise<string>;
  /** サイドバーに出す行。task は、見ているタスク。スクリプトが終わるまで待つ */
  rows(plugin: string, task: number | null): Promise<PluginRow[]>;
  /** 全部のタスクのカードに足すもの。スクリプトが終わるまで待つ */
  cards(plugin: string): Promise<PluginCard[]>;
  /** 打った言葉で探す。task は、見ているタスク。start なら、選んだもので、そのプロジェクトの新しいタスクを始める */
  search(plugin: string, query: string, at: { task: number | null } | { project: number; start: true }): Promise<PluginHit[]>;
  /** プラグインのフォルダを Finder で開く。null なら、プラグインを置くフォルダ */
  openFolder(plugin: string | null): Promise<void>;
}
