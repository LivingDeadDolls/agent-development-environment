// プラグインのページの中で、ページのスクリプトより先に動く（pages.rs が、全部の枠に入れる）。
// 中で起きたことは本体に届かないので、知らないと困るものだけを知らせる。受けるのは ui/src/features/plugin-page/PluginPage.svelte
if (parent !== window && parent === top) {
  const tell = (what) => parent.postMessage(what, '*');
  // キーボードが、ここに来た・離れた。開いたときは、読み込む前に来ている
  addEventListener('focus', () => tell({ focus: true }));
  addEventListener('blur', () => tell({ focus: false }));
  if (document.hasFocus()) tell({ focus: true });
  // 日本語などを変換している間は、⌘ の付かないショートカットを受け取らせない（keys.rs）
  addEventListener('compositionstart', () => tell({ composing: true }), true);
  addEventListener('compositionend', () => tell({ composing: false }), true);
  // WebKit が最初から持つメニュー（再読み込みなど）は、本体と同じく出さない
  addEventListener('contextmenu', (event) => event.preventDefault());
}
