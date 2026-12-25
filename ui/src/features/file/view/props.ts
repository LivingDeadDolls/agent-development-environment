import type { OpenFile } from '../../../app/documents.svelte.ts';
import type { FileData } from '../../../domain/document.ts';

/** ファイルを見せる画面に渡すもの。ファイルが替わると、作り直される。 */
export interface ViewProps {
  task: number;
  file: OpenFile;
  /** ファイルをそのまま読む URL。外で書き換えられると、替わる */
  url: string;
  /** 使っているペインか */
  focused: boolean;
  /** ペインの data。開いたときに指された行など */
  at: FileData;
  /** 横に並べているときの、カーソルの行（1 から） */
  line?: number;
  /** 見ている所を覚える。次に開いたときに、at.place で届く */
  onPlace: (place: string) => void;
}
