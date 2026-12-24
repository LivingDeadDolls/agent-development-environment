import type { OpenFile } from '../../../app/documents.svelte.ts';

/** ファイルを見せる画面に渡すもの。ファイルが替わると、作り直される。 */
export interface ViewProps {
  task: number;
  file: OpenFile;
  /** ファイルをそのまま読む URL。外で書き換えられると、替わる */
  url: string;
  /** 使っているペインか */
  focused: boolean;
  /** 横に並べているときの、カーソルの行（1 から） */
  line?: number;
}
