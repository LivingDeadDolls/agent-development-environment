// 使用量の返事（標準入力）から、サイドバーの行「見出し<タブ>値<タブ>割合<タブ>説明<タブ>色」を出す。
// 引数は、claude か codex と、設定ディレクトリと、登録したアカウント（「仕事=~/.claude-work, 個人=~/.claude-home」）。
// 返事の形は、claude が公式の文書の SDKUsageReport（https://code.claude.com/docs/en/agent-sdk/typescript）の rate_limits、
// codex が `codex app-server generate-ts` の GetAccountRateLimitsResponse
ObjC.import('Foundation');

const NAMES = { claude: 'Claude', codex: 'Codex' };

/** 戻る時刻。今日でなければ、日付も付ける */
function clock(at) {
  const time = `${at.getHours()}:${String(at.getMinutes()).padStart(2, '0')}`;
  return at.toDateString() === new Date().toDateString() ? time : `${at.getMonth() + 1}/${at.getDate()} ${time}`;
}

/** 枠の長さ（分）の呼び方 */
function span(minutes) {
  for (const [unit, length] of [['週', 10080], ['日', 1440], ['時間', 60]]) {
    if (minutes % length === 0) return minutes === 10080 ? unit : `${minutes / length} ${unit}`;
  }
  return `${minutes} 分`;
}

/** 説明の頭に付ける、アカウントの名前。設定ディレクトリを決めていなければ空 */
let account = '';

/** 枠 1 つ。at は、戻る時刻（分からなければ null） */
function row(name, window, percent, at, tone) {
  const used = `${Math.round(percent)}%`;
  const back = at && clock(new Date(at));
  return [`${name} ${window}`, back ? `${used} ・ ${back} まで` : used, percent, `${account}${window}の枠を ${used} 使っています。${back ? `${back} に戻ります` : ''}`, tone ?? ''].join('\t');
}

/** 枠の一覧。プランの枠が無ければ空、取れていなければ null */
const windows = {
  claude(answer) {
    const { rate_limits: usage, rate_limits_available: available } = answer.response.response;
    if (available === false) return [];
    if (!usage) return null;
    const old = [['session', usage.five_hour], ['weekly_all', usage.seven_day]].filter(([, window]) => window).map(([kind, { utilization, resets_at }]) => ({ kind, percent: utilization, resets_at }));
    return (usage.limits ?? old).map(({ kind, percent, resets_at, severity, scope }) => {
      const only = scope?.model?.display_name ?? scope?.surface?.display_name;
      const window = { session: '5 時間', weekly_all: '週', weekly_scoped: '週' }[kind] ?? kind;
      return row(NAMES.claude, only ? `${window}（${only}）` : window, percent, resets_at, { warning: 'warning', critical: 'error' }[severity]);
    });
  },
  codex({ result, error }) {
    if (error) return /authentication required/.test(error.message) ? [] : null;
    const { primary, secondary } = result.rateLimits;
    // resetsAt は秒。色を決める値は返らないので、こちらで決める
    return [primary, secondary].filter(Boolean).map(({ usedPercent, windowDurationMins, resetsAt }) => row(NAMES.codex, span(windowDurationMins), usedPercent, resetsAt && resetsAt * 1000, usedPercent >= 100 ? 'error' : usedPercent >= 80 ? 'warning' : ''));
  },
};

function run([agent, place, accounts]) {
  const named = accounts.split(',').map((one) => one.split('=').map((part) => part.trim())).find(([, folder]) => folder && folder === place);
  if (place) account = `${named ? named[0] : place}: `;
  const text = $.NSString.alloc.initWithDataEncoding($.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile, $.NSUTF8StringEncoding).js.trim();
  const note = (value, detail) => [NAMES[agent], value, '', detail].join('\t');
  if (text === 'missing') return note('見つかりません', `${agent} が入っていません。使わなければ、設定の「プラグイン」の「使用量」でオフにできます`);
  let found = null;
  try {
    found = text && windows[agent](JSON.parse(text));
  } catch {
    // 返事の形が変わった
  }
  if (!found) return note('取得できません', 'ネットワークにつながっているか確認してください');
  return found.join('\n') || note('枠なし', 'ログインしていないか、API キーで使っているため、プランの枠がありません');
}
