import type { Extension } from '@codemirror/state';
import { showMinimap } from '@replit/codemirror-minimap';

/** 右の端に、全体の形を小さく出す。押すと、そこへ動く。使うときに読み込む（editor.ts）。 */
export const minimap: Extension = showMinimap.compute(['doc'], () => ({ create: () => ({ dom: document.createElement('div') }), displayText: 'blocks', showOverlay: 'always' }));
