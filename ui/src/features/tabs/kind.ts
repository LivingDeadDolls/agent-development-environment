import type { Component } from 'svelte';
import type { IconName } from '../../components/icons.ts';
import type { Label } from '../../domain/layout.ts';

/** タブの中身の種類。足すときは App.svelte の表に 1 行足す（タブの側は、種類の名前で分岐しない）。 */
export interface TabKind {
  /** onExit は、中身が自分で終わったとき。タブを閉じる */
  view: Component<{ task: number; tab: number; focused: boolean; onExit: () => void }>;
  icon: IconName;
  /** タブに出す名前 */
  title: (label: Label) => string;
}
