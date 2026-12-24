// codex debug models の返事（標準入力）から、選択肢を「値<タブ>表示名」で並べる。引数は、設定の項目と、選んでいるモデル
ObjC.import('Foundation');

function run([key, chosen]) {
  const text = $.NSString.alloc.initWithDataEncoding($.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile, $.NSUTF8StringEncoding).js;
  // hide は、codex の /model にも出ないもの
  const models = JSON.parse(text).models.filter(({ visibility }) => visibility === 'list').sort((a, b) => a.priority - b.priority);
  if (key === 'effort') {
    // モデルを指定しないときは、codex の既定（先頭のもの）とみなす
    const model = models.find(({ slug }) => slug === chosen) ?? models[0];
    return model.supported_reasoning_levels.map(({ effort }) => effort).join('\n');
  }
  return models.map(({ slug, display_name }) => `${slug}\t${display_name}`).join('\n');
}
