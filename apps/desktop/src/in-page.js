// プラグインのページの中で、ページのスクリプトより先に動く（pages.rs が、全部の枠に入れる）。
// 中で起きたことは本体に届かないので、知らないと困るものだけを知らせる。受けるのは ui/src/features/plugin-page/PluginPage.svelte
if (parent !== window && parent === top) {
  const tell = (what) => parent.postMessage(what, '*');
  // キーボードが、ここに来た・離れた。開いたときは、読み込む前に来ている
  addEventListener('focus', () => tell({ focus: true }));
  addEventListener('blur', () => tell({ focus: false }));
  if (document.hasFocus()) tell({ focus: true });
  // メニューのキー（⌘T など）は、ここからでも効く。⌃Tab だけは、メニューに戻らない
  addEventListener(
    'keydown',
    (event) => {
      if (event.key !== 'Tab' || !event.ctrlKey) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      tell({ tab: event.shiftKey ? 'previous' : 'next' });
    },
    true,
  );
  // WebKit が最初から持つメニュー（再読み込みなど）は、本体と同じく出さない
  addEventListener('contextmenu', (event) => event.preventDefault());
}
