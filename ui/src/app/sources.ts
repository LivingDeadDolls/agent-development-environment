import type { PickRow } from '../components/PickDialog.svelte';

/** 探して見つかるもの 1 つ。label・detail・words のどれかに、打った言葉が全部あれば見つかる。 */
export interface Found extends Omit<PickRow, 'deeper'> {
  /** 画面には出さない、別の言い方（空白で区切る） */
  words?: string;
  /** 選んだときにすること。探す画面を閉じて、キーボードが元の所に戻ってから呼ばれる */
  run?: () => unknown;
  /** 選ぶと、閉じずに、続けてこの中から選ぶ。asking は、そのとき入力欄に薄く出す文字（無ければ label） */
  asking?: string;
  next?: () => Found[] | Promise<Found[]>;
}

/** 探す元。足すときは、作る関数を機能のフォルダに置き、App.svelte の sources に 1 行足す。 */
export interface Source {
  /** ほかの元と重ならない名前 */
  id: string;
  /** 見出し */
  title: () => string;
  /** この記号で始めると、これだけから探す */
  mark?: string;
  /** 探す画面を開くたびに、1 回呼ばれる。並べた順は、同じくらい合うときの順になる */
  load?: () => Found[] | Promise<Found[]>;
  /** 打つ前に見せるもの。無ければ、打つまで出さない */
  first?: (all: Found[]) => Found[];
  /** 全部を先に読めないもの（会話の中身など）を、打つたびに探す。返したものは、そのまま一番下に出す。signal は、続きを打って、もう要らなくなったとき */
  find?: (query: string, signal: AbortSignal) => Promise<Found[]>;
  /** 探す画面を閉じた */
  close?: () => void;
}
