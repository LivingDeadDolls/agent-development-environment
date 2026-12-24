import type { Component } from 'svelte';
import type { IconName } from '../../components/icons.ts';

/** サイドパネルの中身に渡すもの。 */
export interface PanelProps {
  /** 開いているタスク。中身は、タスクごとに作り直される */
  task: number;
  /** 自分の名前（PanelView の id） */
  kind: string;
  /** キーボードの相手か。変わったら、自分で受け取りに行く */
  focused: boolean;
  /** 覚えておいたもの（どのタスクでも同じ）。無ければ null */
  data: unknown;
  /** 覚えておく。アプリを開き直しても残る */
  onData: (data: unknown) => Promise<void>;
}

/** サイドパネルの中身。足すときは App.svelte の views に 1 つ足す。並びが、そのまま上のタブの順になる。 */
export interface PanelView {
  /** 名前。標準のものは crates/app-core/src/commands/panel.rs の VIEWS と同じ */
  id: string;
  title: string;
  /** 表のアイコンか、画像の URL */
  icon: IconName | { image: string };
  view: Component<PanelProps>;
}
