// アプリのエディター。引数が無ければ、この Mac にあるものを「ID<タブ>名前」で並べる。ID を渡すと、その場所を出す。
// 開くのは open.sh。パスをここに渡すと、濁点が別の文字に分かれ、エディターが別のファイルとみなす
ObjC.import('AppKit');

/** 開き方は open.sh。VS Code を元にしたものは、ここに足すだけで開ける */
const IDS = [
  'com.microsoft.VSCode',
  'com.microsoft.VSCodeInsiders',
  'com.vscodium',
  'com.todesktop.230313mzl4w4u92', // Cursor
  'com.exafunction.windsurf',
  'com.google.antigravity-ide',
  'dev.kiro.desktop',
  'com.trae.app',
  'dev.zed.Zed',
  'com.sublimetext.4',
  'com.apple.dt.Xcode',
  'com.jetbrains.intellij',
  'com.jetbrains.intellij.ce',
  'com.jetbrains.WebStorm',
  'com.jetbrains.pycharm',
  'com.jetbrains.pycharm.ce',
  'com.jetbrains.PhpStorm',
  'com.jetbrains.goland',
  'com.jetbrains.rubymine',
  'com.jetbrains.CLion',
  'com.jetbrains.rustrover',
  'com.jetbrains.rider',
  'com.google.android.studio',
];

const find = (id) => $.NSWorkspace.sharedWorkspace.URLForApplicationWithBundleIdentifier(id);
/** Finder に出る名前。変わることがあるので（Cursor や Windsurf）、ここには書かない */
const name = (url) => $.NSFileManager.defaultManager.displayNameAtPath(url.path).js.replace(/\.app$/, '');

function run([id]) {
  if (id) {
    const app = find(id);
    if (!IDS.includes(id) || app.isNil()) throw new Error(`${id} is not here`);
    return app.path.js;
  }
  const here = IDS.map((id) => [id, find(id)]).filter(([, url]) => !url.isNil());
  // 1 つも無いときに、空の行を出さない
  return here.map(([id, url]) => `${id}\t${name(url)}`).join('\n') || undefined;
}
