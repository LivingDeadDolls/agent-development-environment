import type { search } from '@codemirror/search';
import { mount, unmount } from 'svelte';
import type { Translate } from '../../domain/translate.ts';
import FindReplace from './FindReplace.svelte';

/** 探す・置き換える欄を、CodeMirror の枠の中に出す。 */
export const findPanel = (t: Translate): Parameters<typeof search>[0] => ({
  top: true,
  createPanel(view) {
    const dom = document.createElement('div');
    const changed = $state({ count: 0 });
    let bar: ReturnType<typeof FindReplace> | undefined;
    return {
      dom,
      top: true,
      // 作っている途中の view には、まだ頼めない
      mount: () => (bar = mount(FindReplace, { target: dom, props: { view, t, changed } })),
      update: ({ docChanged, selectionSet }) => void (changed.count += Number(docChanged || selectionSet)),
      destroy: () => void (bar && unmount(bar)),
    };
  },
});
