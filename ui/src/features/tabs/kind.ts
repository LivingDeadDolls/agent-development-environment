import type { Component } from 'svelte';
import type { IconName } from '../../components/icons.ts';
import type { Label, Pane } from '../../domain/layout.ts';

/** ペインの中身に渡すもの。 */
export interface PaneProps {
  task: number;
  /** ペインの番号。中のターミナルの番号でもある */
  pane: number;
  kind: string;
  /** 何を見せているか（ファイルのパス、URL など）。無ければ undefined */
  data: unknown;
  /** キーボードの相手か。変わったら、自分で受け取りに行く */
  focused: boolean;
  /** 見えているか。残す中身（TabKind の keep）は、隠れている間も動く */
  shown: boolean;
  /** 分割して、ほかのペインと一緒に見せているか */
  divided: boolean;
  /** data を変える。開き直しても残る。失敗したら（大きすぎるなど）、画面に出してから reject する */
  onData: (data: unknown) => Promise<void>;
  /** 中身が自分で終わった。ペインを閉じる */
  onExit: () => void;
}

/** ペインの中身。足すときは App.svelte の表に 1 行足す（タブの側は、種類の名前で分岐しない）。 */
export interface TabKind {
  view: Component<PaneProps>;
  /** 表のアイコンか、画像の URL か、ファイル（名前から種類の絵を引く） */
  icon: IconName | { image: string } | { file: string };
  /** 中身が、自分で背景を塗る。塗らない所からは、画面の下に敷いたものが見える */
  bare?: boolean;
  /** ペインの名前 */
  title: (label: Label) => string;
  /** 仮のもの。次に開いたものと入れ替わる（名前を斜めの字にする） */
  passing?: boolean;
  /**
   * 別のタブやタスクに移っても、隠すだけで作り直さない（入力の途中や、読んでいた所が残る）。隠れている間も動き、メモリも使う。
   * 無ければ、移ると消えて、戻ると作り直す
   */
  keep?: boolean;
}

/** ペインから、その中身を引く。どのペインにも、必ず何かを返す（描けないと、閉じることもできない）。 */
export type KindOf = (pane: Pane) => TabKind;
