import type { Layout, Running, Side } from '../domain/layout.ts';

/** タブと分割。変える口は、変えた後の並びを返す。失敗したら Message で reject する。 */
export interface LayoutPort {
  layout(task: number): Promise<Layout>;
  /** 前に出ているグループの次に、ターミナル 1 つのグループを足し、前に出す */
  addGroup(task: number): Promise<Layout>;
  /** グループで最後に使っていた区画を分け、side の側にターミナルを開く */
  splitGroup(task: number, group: number, side: Side): Promise<Layout>;
  /** 別のグループの pane の side の側に、中の分割を保ったまま入れる */
  mergeGroup(task: number, group: number, pane: number, side: Side): Promise<Layout>;
  /** 区画を、すぐ右の新しいグループにする */
  detachPane(task: number, pane: number): Promise<Layout>;
  /** 中のシェルを全部止める。止められないものがあれば、それを残して失敗する */
  closeGroup(task: number, group: number): Promise<Layout>;
  /** 中のシェルも止める */
  closePane(task: number, pane: number): Promise<Layout>;
  selectGroup(task: number, group: number): Promise<Layout>;
  focusPane(task: number, pane: number): Promise<Layout>;
  /** index 番目に動かす */
  moveGroup(task: number, group: number, index: number): Promise<Layout>;
  /** 前に出ているグループの、並んだ区画の大きさをそろえる */
  equalizePanes(task: number): Promise<Layout>;
  resizeSplit(task: number, split: number, ratio: number): Promise<Layout>;
  /** 動いているターミナルの全部。サイドバーの順 */
  running(): Promise<Running[]>;
  /** 区画のどれかの中で、何かが動いている途中か */
  panesBusy(task: number, panes: number[]): Promise<boolean>;
  /** それぞれの区画の中で動いているコマンドの名前。動いていないか、分からなければ null */
  paneCommands(task: number, panes: number[]): Promise<(string | null)[]>;
}
