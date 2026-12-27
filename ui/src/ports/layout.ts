import type { Active, Content, Front, Layout, Opened, Panel, Running, Side } from '../domain/layout.ts';

/** タブと分割。変える口は、変えた後の並びを返す。失敗したら Message で reject する。 */
export interface LayoutPort {
  layout(task: number): Promise<Layout>;
  /** 前に出ているグループの次に、content（無ければターミナル）を 1 つ入れたグループを足し、前に出す */
  addGroup(task: number, content?: Content): Promise<Layout>;
  /** ペインを分け、side の側に content（無ければターミナル）を開く */
  splitPane(task: number, pane: number, side: Side, content?: Content): Promise<Layout>;
  /** 別のグループの pane の side の側に、中の分割を保ったまま入れる */
  mergeGroup(task: number, group: number, pane: number, side: Side): Promise<Layout>;
  /** ペインを、グループの中の side の端へ動かす */
  placePane(task: number, pane: number, side: Side): Promise<Layout>;
  /** ペインを、同じグループの to の side の側へ動かす */
  placePaneBeside(task: number, pane: number, to: number, side: Side): Promise<Layout>;
  /** 分割の形はそのままで、グループの中の index 番目に動かす */
  movePane(task: number, pane: number, index: number): Promise<Layout>;
  /** ペインを、すぐ右の新しいグループにする */
  detachPane(task: number, pane: number): Promise<Layout>;
  /** 中のシェルも止める */
  closePane(task: number, pane: number): Promise<Layout>;
  /** まとめて閉じられなければ、何も閉じずに null を返す */
  closePanesTogether(task: number, panes: number[]): Promise<Layout | null>;
  /** ペインを使う。そのグループを前に出す */
  focusPane(task: number, pane: number): Promise<Layout>;
  /** index 番目に動かす */
  moveGroup(task: number, group: number, index: number): Promise<Layout>;
  /** 前に出ているグループの、並んだペインの大きさをそろえる */
  equalizePanes(task: number): Promise<Layout>;
  resizeSplit(task: number, split: number, ratio: number): Promise<Layout>;
  /** 右のサイドパネルの、覚えてある状態 */
  panel(): Promise<Panel>;
  setPanel(panel: Panel): Promise<void>;
  /** ペインが何を見せているかを変える */
  setPaneData(task: number, pane: number, data: unknown): Promise<Layout>;
  /** ペインに名前を付ける。空なら、中身が決める名前に戻す */
  renamePane(task: number, pane: number, title: string): Promise<Layout>;
  /** 中のプログラム（無ければシェル）が今いるフォルダの名前。分からなければ null */
  paneFolder(task: number, pane: number): Promise<string | null>;
  /** 中のプログラム（無ければシェル）が動き始めた時刻（1970 年からの秒）。分からなければ null */
  paneStarted(task: number, pane: number): Promise<number | null>;
  /** 動いているターミナルの全部。サイドバーの順 */
  running(): Promise<Running[]>;
  /** 全部のタスクの、開いているタブ。サイドバーと、タブ列の順 */
  tabs(): Promise<Opened[]>;
  /** ペインのどれかの中で、何かが動いている途中か */
  panesBusy(task: number, panes: number[]): Promise<boolean>;
  /** それぞれのペインの中で、前面にあるもの。seen は、利用者が見ているペイン（作業の結果は、見たら消える） */
  paneFronts(task: number, panes: number[], seen: number[]): Promise<Front[]>;
  /** 中で何かが動いているか、状態を知らせているペインの全部 */
  active(): Promise<Active[]>;
}
