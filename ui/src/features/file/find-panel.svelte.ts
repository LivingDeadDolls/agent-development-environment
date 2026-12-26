import { openSearchPanel, search } from '@codemirror/search';
import type { Extension } from '@codemirror/state';
import type { EditorView } from '@codemirror/view';
import { mount, unmount, untrack } from 'svelte';
import type { Translate } from '../../domain/translate.ts';
import FindReplace from './FindReplace.svelte';

/** 探す・置き換える欄を、CodeMirror の枠の中に出す。エディターごとに作る。 */
export function findPanel(t: Translate): { extension: Extension; open: (view: EditorView) => void } {
  let bar: ReturnType<typeof FindReplace> | undefined;
  const extension = search({
    top: true,
    createPanel(view) {
      const dom = document.createElement('div');
      const changed = $state({ count: 0 });
      return {
        dom,
        top: true,
        // 作っている途中の view には、まだ頼めない
        mount: () => (bar = mount(FindReplace, { target: dom, props: { view, t, changed } })),
        // 欄の $effect の中からも呼ばれる。数を読んだことにすると、その $effect が、自分で自分を動かし続ける
        update: ({ docChanged, selectionSet }) => untrack(() => void (changed.count += Number(docChanged || selectionSet))),
        destroy() {
          if (bar) void unmount(bar);
          bar = undefined;
        },
      };
    },
  });
  return {
    extension,
    open(view) {
      // もう開いていれば、欄に戻る。CodeMirror に頼むと、自前の欄は見つけられない
      if (bar) bar.focus(true);
      else openSearchPanel(view);
    },
  };
}
