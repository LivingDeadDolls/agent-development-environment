import type { Layout, Running, Side } from '../domain/layout.ts';

/** タブと分割。変える口は、変えた後の並びを返す。失敗したら Message で reject する。 */
export interface LayoutPort {
  layout(task: number): Promise<Layout>;
  /** ターミナルのタブを足し、前に出す。pane が null なら、今使っている区画に */
  addTab(task: number, pane: number | null): Promise<Layout>;
  /** 区画を分け、side の側にターミナルを開く */
  splitPane(task: number, pane: number, side: Side): Promise<Layout>;
  /** 中のシェルも止める */
  closeTab(task: number, tab: number): Promise<Layout>;
  selectTab(task: number, tab: number): Promise<Layout>;
  /** 同じ区画の中で、index 番目に動かす */
  moveTab(task: number, tab: number, index: number): Promise<Layout>;
  /** 別の区画へ動かす。side があれば、pane をその側に分けて置く */
  moveTabTo(task: number, tab: number, pane: number, side: Side | null): Promise<Layout>;
  /** 並んだ区画の大きさをそろえる */
  equalizePanes(task: number): Promise<Layout>;
  resizeSplit(task: number, split: number, ratio: number): Promise<Layout>;
  /** 動いているターミナルの全部。サイドバーの順 */
  running(): Promise<Running[]>;
  /** タブの中で、何かが動いている途中か */
  tabBusy(task: number, tab: number): Promise<boolean>;
  /** それぞれのタブの中で動いているコマンドの名前。動いていないか、分からなければ null */
  tabCommands(task: number, tabs: number[]): Promise<(string | null)[]>;
}
