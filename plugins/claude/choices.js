// claude の list_models の返事（標準入力）から、選択肢を「値<タブ>表示名」で並べる。引数は、設定の項目と、選んでいるモデル
ObjC.import('Foundation');

/** claude-opus-5-6 → Opus 5.6。opus は、版が上がると中身が変わるので、今の版を見せる */
function title({ value, resolvedModel, displayName }) {
  const [, family, major, minor] = /^claude-([a-z]+)-(\d+)(?:-(\d{1,2}))?(?!\d)/.exec(resolvedModel ?? '') ?? [];
  if (!family) return displayName || value;
  const name = `${family[0].toUpperCase()}${family.slice(1)} ${major}${minor ? `.${minor}` : ''}`;
  return value.endsWith('[1m]') ? `${name} (1M)` : name;
}

function run([key, chosen]) {
  const text = $.NSString.alloc.initWithDataEncoding($.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile, $.NSUTF8StringEncoding).js;
  const line = text.split('\n').find((line) => line.includes('"control_response"'));
  const models = JSON.parse(line).response.response.models;
  if (key === 'effort') {
    // default は、モデルを指定しないときのもの
    const model = models.find(({ value }) => value === chosen) ?? models.find(({ value }) => value === 'default') ?? {};
    return (model.supportedEffortLevels ?? []).join('\n');
  }
  // disabled は、claude を更新しないと使えないもの。opusplan は、claude の設定で選んでいるときだけ一覧に出るが、いつでも使える
  const usable = models.filter(({ value, disabled }) => !['default', 'opusplan'].includes(value) && !disabled);
  return [...usable.map((model) => `${model.value}\t${title(model)}`), 'opusplan'].join('\n');
}
