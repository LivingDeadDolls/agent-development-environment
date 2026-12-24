// 使用量の返事（標準入力）から、サイドバーの行「見出し<タブ>値<タブ>割合<タブ>説明<タブ>色」を出す。
// 引数は、claude か codex と、設定ディレクトリと、登録したアカウント（「仕事=~/.claude-work, 個人=~/.claude-home」）と、画面の言語。
// 返事の形は、claude が公式の文書の SDKUsageReport（https://code.claude.com/docs/en/agent-sdk/typescript）の rate_limits、
// codex が `codex app-server generate-ts` の GetAccountRateLimitsResponse
ObjC.import('Foundation');

const NAMES = { claude: 'Claude', codex: 'Codex' };
/** 枠の長さの単位（分） */
const UNITS = [['week', 10080], ['days', 1440], ['hours', 60], ['minutes', 1]];
let texts;
const t = (key, values = {}) => texts[key].replace(/\{(\w+)\}/g, (_, name) => values[name]);

/** 戻る時刻。今日でなければ、日付も付ける */
function clock(at) {
  const time = `${at.getHours()}:${String(at.getMinutes()).padStart(2, '0')}`;
  return at.toDateString() === new Date().toDateString() ? time : `${at.getMonth() + 1}/${at.getDate()} ${time}`;
}

/** 枠の長さ（分）の呼び方 */
function span(minutes) {
  const [unit, length] = UNITS.find(([unit, length]) => (unit === 'week' ? minutes === length : minutes % length === 0));
  return t(unit, { n: minutes / length });
}

/** 枠 1 つ。at は、戻る時刻（分からなければ null）。account は、説明の頭に付ける名前 */
function row(agent, account, { window, percent, at, tone = '' }) {
  const used = `${Math.round(percent)}%`;
  const time = at && clock(new Date(at));
  return [`${NAMES[agent]} ${window}`, time ? t('until', { used, time }) : used, percent, `${account && `${account}: `}${t('used', { window, used })}${time ? t('resets', { time }) : ''}`, tone].join('\t');
}

/** 枠の一覧。プランの枠が無ければ空、取れていなければ null */
const windows = {
  claude(answer) {
    const { rate_limits: usage, rate_limits_available: available } = answer.response.response;
    if (available === false) return [];
    if (!usage) return null;
    // limits が無い返事では、決まった名前の枠を見る
    const named = [['session', usage.five_hour], ['weekly_all', usage.seven_day]].filter(([, window]) => window).map(([kind, { utilization, resets_at }]) => ({ kind, percent: utilization, resets_at }));
    return (usage.limits ?? named).map(({ kind, percent, resets_at, severity, scope }) => {
      const name = scope?.model?.display_name ?? scope?.surface?.display_name;
      const window = { session: t('hours', { n: 5 }), weekly_all: t('week'), weekly_scoped: t('week') }[kind] ?? kind;
      return { window: name ? t('only', { window, name }) : window, percent, at: resets_at, tone: { warning: 'warning', critical: 'error' }[severity] };
    });
  },
  codex({ result, error }) {
    if (error) return /authentication required/.test(error.message) ? [] : null;
    const { primary, secondary } = result.rateLimits;
    // resetsAt は秒。色を決める値は返らないので、こちらで決める
    return [primary, secondary].filter(Boolean).map(({ usedPercent, windowDurationMins, resetsAt }) => ({ window: span(windowDurationMins), percent: usedPercent, at: resetsAt && resetsAt * 1000, tone: usedPercent >= 100 ? 'error' : usedPercent >= 80 ? 'warning' : '' }));
  },
};

const file = (path) => $.NSString.stringWithContentsOfFileEncodingError(path, $.NSUTF8StringEncoding, null).js;

function run([agent, place, accounts, language]) {
  const all = JSON.parse(file('texts.json'));
  texts = all[language] ?? all.en;
  const named = accounts.split(',').map((one) => one.split('=').map((part) => part.trim())).find(([, folder]) => folder && folder === place);
  const text = $.NSString.alloc.initWithDataEncoding($.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile, $.NSUTF8StringEncoding).js.trim();
  const note = (key) => [NAMES[agent], t(key), '', t(`${key}Detail`, { command: agent })].join('\t');
  if (['missing', 'failed'].includes(text)) return note(text);
  let found = null;
  try {
    found = text && windows[agent](JSON.parse(text));
  } catch {
    // 返事の形が変わった
  }
  // 何も出さなければ、前の値を使う（usage.sh）
  if (!found) return undefined;
  return found.map((one) => row(agent, named ? named[0] : place, one)).join('\n') || note('none');
}
