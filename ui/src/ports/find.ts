import type { FoundFile, FoundSymbol, Hits, SearchQuery } from '../domain/find.ts';

/** タスクの作業フォルダの中を探す。失敗したら Message で reject する。 */
export interface FindPort {
  /** 名前でファイルを探す。空なら、最近開いたもの。fresh は、探す画面を開いた最初の 1 回だけ（名前を集め直す）。more なら、少し待ってもう一度聞くと、増えることがある */
  names(task: number, query: string, fresh: boolean): Promise<{ found: FoundFile[]; more: boolean }>;
  /** 関数や型などを、名前で全体から探す */
  symbols(task: number, query: string, fresh: boolean): Promise<FoundSymbol[]>;
  /** 名前で探す画面を閉じた */
  closeNames(): void;
  /** 中身を探し、見つかるたびに act に渡す（パスの順）。動くのは 1 つだけで、次に呼ぶと、前のものは途中で終わる。names は、名前が合ったファイル、more は、多すぎて途中でやめたこと */
  contents(task: number, query: SearchQuery, act: (found: Hits[]) => void): Promise<{ names: string[]; more: boolean }>;
  /** 動いている中身の検索をやめる */
  stop(): void;
}
