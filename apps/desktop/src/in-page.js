// プラグインのページの中で、ページのスクリプトより先に動く（pages.rs が、全部の枠に入れる）。
// 中で起きたことのうち、本体が知らないと困るものを知らせ、ページから使える口（window.plugin）を用意する。
// 相手は ui/src/features/plugin-page/PluginPage.svelte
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

  /** 返事を待っているもの（番号 → 結果の渡し先） */
  const asked = new Map();
  let last = 0;
  const ask = (what) =>
    new Promise((resolve, reject) => {
      asked.set(++last, { resolve, reject });
      tell({ ...what, id: last });
    });
  const colors = new CSSStyleSheet();
  document.adoptedStyleSheets = [colors];
  // 本体から引き継いだ言語だけを更新する。ページが自分で決めたものは替えない。
  let inherited;
  function language(lang) {
    const root = document.documentElement;
    if (!root) return addEventListener('DOMContentLoaded', () => language(lang), { once: true });
    if (root.lang === lang) return;
    if (!root.lang || root.lang === inherited) root.lang = inherited = lang;
  }
  addEventListener('message', (event) => {
    if (event.source !== parent) return;
    event.stopImmediatePropagation();
    const { id, value, error, css, lang } = event.data;
    if (css !== undefined) colors.replaceSync(css);
    if (lang !== undefined) language(lang);
    const { resolve, reject } = asked.get(id) ?? {};
    asked.delete(id);
    if (error === undefined) resolve?.(value);
    else reject?.(new Error(error));
  });
  window.plugin = {
    /** このプラグインのコマンドを動かし、出力（文字）を返す。失敗したら、その理由で reject する */
    run: (command, ...args) => ask({ run: command, args: args.map(String) }),
    /** このタブに save したもの。無ければ null */
    load: () => ask({ load: true }),
    /** このタブに覚えておく（JSON にできるもの）。アプリを開き直しても残る。title（文字）があれば、タブの名前になる */
    save: (value) => ask({ save: value }),
    /** 見えているか。別のタブに移って隠れている間も動くので、決めた間隔で何かをするなら、先に確かめる */
    visible: () => ask({ visible: true }),
  };
  tell({ ready: true });
}
