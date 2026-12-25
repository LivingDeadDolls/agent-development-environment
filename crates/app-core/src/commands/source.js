// 要素を作った、元のファイルの場所。開発用のビルドだけが、要素に残している（Svelte・React・Vue）。ページの世界で動くので、返すものは信用しない。
(selector) => {
  for (let el = document.querySelector(selector); el; el = el.parentElement) {
    const svelte = el.__svelte_meta?.loc;
    if (svelte) return `${svelte.file}:${svelte.line}`;
    for (let one = el[Object.keys(el).find((key) => key.startsWith('__reactFiber$'))]; one; one = one._debugOwner) {
      if (one._debugSource) return `${one._debugSource.fileName}:${one._debugSource.lineNumber}`;
      // React 19 からは、作った所のスタックだけが残る。行は、変換した後のもので、元のファイルと合わないので、出さない
      const made = one._debugStack?.stack?.match(/https?:\/\/[^\s)]+/g)?.find((url) => !/node_modules|\/@/.test(url));
      if (made) return new URL(made).pathname.replace(/(:\d+)+$/, '');
    }
    const vue = el.__vueParentComponent?.type?.__file;
    if (vue) return vue;
  }
  return null;
}
