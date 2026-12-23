import type { Component } from 'svelte';
import type { IconName } from '../../components/icons.ts';

/** タブの中身の種類。足すときは App.svelte の表に 1 行足す（タブの側は、種類の名前で分岐しない）。 */
export interface TabKind {
  /** onExit は、中身が自分で終わったとき。タブを閉じる */
  view: Component<{ task: number; tab: number; focused: boolean; onExit: () => void }>;
  icon: IconName;
  /** タブに出す名前。number は、同じ種類の中での番号 */
  title: (number: number) => string;
}
