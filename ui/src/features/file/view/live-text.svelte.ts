import type { OpenFile } from '../../../app/documents.svelte.ts';

/** 打つ手が止まってから、作り直すまで（ミリ秒） */
const PAUSE = 150;

/** 直しているファイルの、今の中身。打つたびではなく、手が止まったら替わる。部品を作るときに呼ぶ。 */
export function liveText(file: () => OpenFile): { readonly text: string } {
  let text = $state.raw(file().text);
  $effect(() => {
    const own = file();
    void own.changes;
    const timer = setTimeout(() => (text = own.text), PAUSE);
    return () => clearTimeout(timer);
  });
  return {
    get text() {
      return text;
    },
  };
}
