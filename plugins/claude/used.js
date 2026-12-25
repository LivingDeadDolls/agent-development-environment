// claude の get_usage の返事（標準入力）を「長さ（分）:使った割合:色:名前」にして、タブで区切る。形は、公式の文書の SDKUsageReport
// （https://code.claude.com/docs/en/agent-sdk/typescript）の rate_limits。枠は、それぞれ無いことがある
ObjC.import('Foundation');

/** 出す順。weekly_scoped は、特定のモデル（Fable など）だけの週の枠で、モデルの名前を見出しにする */
const MINUTES = { session: 300, weekly_all: 10080, weekly_scoped: 10080 };
const TONES = { warning: 'warning', critical: 'error' };

const nameOf = (scope) => (scope?.model?.display_name ?? scope?.surface?.display_name ?? '').replace(/[\s:=]+/g, ' ');

function run() {
  const text = $.NSString.alloc.initWithDataEncoding($.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile, $.NSUTF8StringEncoding).js;
  const { limits } = JSON.parse(text).response.response.rate_limits ?? {};
  return Object.entries(MINUTES)
    .flatMap(([kind, minutes]) => (limits ?? []).filter((one) => one.kind === kind && (kind !== 'weekly_scoped' || nameOf(one.scope))).map(({ percent, severity, scope }) => [minutes, Math.round(percent), TONES[severity] ?? '', nameOf(scope)].join(':')))
    .join('\t');
}
