// `codex app-server` の account/read の返事（標準入力）を「メールアドレス<タブ>ワークスペース名<タブ>プラン」にする。ログインしていなければ、4 つ目が out
ObjC.import('Foundation');

/** 名前が、返る値と違うもの。codex が /status に出す呼び方（openai/codex の subscription.rs） */
const PLANS = { pro: 'Pro 200', prolite: 'Pro 100', promax: 'Pro 500', team: 'Business', self_serve_business_usage_based: 'Business', self_serve_business_prolite: 'Business Premium', business: 'Enterprise', enterprise_cbp_usage_based: 'Enterprise', enterprise_cbp_automation: 'Enterprise (Automation)', unknown: '' };

function run() {
  const text = $.NSString.alloc.initWithDataEncoding($.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile, $.NSUTF8StringEncoding).js;
  const { account } = JSON.parse(text).result;
  if (!account) return '\t\t\tout';
  // 個人のプランでは、ワークスペース名が無い
  const { email, workspaceName, planType } = account;
  const plan = PLANS[planType] ?? (planType && (planType[0].toUpperCase() + planType.slice(1)).replaceAll('_', ' '));
  return [email, workspaceName, plan].map((one) => (one || '').replace(/\s+/g, ' ')).join('\t');
}
