import type { Direction, Layout } from '../domain/layout.ts';

/** タブと分割。変える口は、変えた後の並びを返す。失敗したら Message で reject する。 */
export interface LayoutPort {
  layout(task: number): Promise<Layout>;
  /** ターミナルのタブを足し、前に出す。pane が null なら、今使っている区画に */
  addTab(task: number, pane: number | null): Promise<Layout>;
  /** 区画を分け、2 つ目にターミナルを開く */
  splitPane(task: number, pane: number, direction: Direction): Promise<Layout>;
  /** 中のシェルも止める */
  closeTab(task: number, tab: number): Promise<Layout>;
  selectTab(task: number, tab: number): Promise<Layout>;
  /** 同じ区画の中で、index 番目に動かす */
  moveTab(task: number, tab: number, index: number): Promise<Layout>;
  resizeSplit(task: number, split: number, ratio: number): Promise<Layout>;
  /** タブの中で、何かが動いている途中か */
  tabBusy(task: number, tab: number): Promise<boolean>;
}
