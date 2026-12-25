// claude の get_usage の返事（標準入力）を「長さ（分）:使った割合:色」にして、空白で区切る。形は、公式の文書の SDKUsageReport
// （https://code.claude.com/docs/en/agent-sdk/typescript）の rate_limits。枠は、それぞれ無いことがある
ObjC.import('Foundation');

const MINUTES = { weekly_all: 10080, session: 300 };
const TONES = { warning: 'warning', critical: 'error' };

function run() {
  const text = $.NSString.alloc.initWithDataEncoding($.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile, $.NSUTF8StringEncoding).js;
  const { limits } = JSON.parse(text).response.response.rate_limits ?? {};
  return Object.entries(MINUTES)
    .flatMap(([kind, minutes]) => (limits ?? []).filter((one) => one.kind === kind).map(({ percent, severity }) => `${minutes}:${Math.round(percent)}:${TONES[severity] ?? ''}`))
    .join(' ');
}
