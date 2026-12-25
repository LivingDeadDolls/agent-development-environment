// `codex app-server` の account/rateLimits/read の返事（標準入力）を「長さ（分）:使った割合:色:」にして、タブで区切る。短い枠を先に出す
ObjC.import('Foundation');

function run() {
  const text = $.NSString.alloc.initWithDataEncoding($.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile, $.NSUTF8StringEncoding).js;
  // API キーで使っているときなどは、result が無い
  const { primary, secondary } = JSON.parse(text).result?.rateLimits ?? {};
  return [primary, secondary]
    .filter((one) => one?.windowDurationMins)
    .sort((a, b) => a.windowDurationMins - b.windowDurationMins)
    // 色を決める値は返らないので、こちらで決める
    .map(({ usedPercent, windowDurationMins }) => `${windowDurationMins}:${Math.round(usedPercent)}:${usedPercent >= 100 ? 'error' : usedPercent >= 80 ? 'warning' : ''}:`)
    .join('\t');
}
