// `codex app-server` の account/read の返事（標準入力）を「メールアドレス<タブ>ワークスペース名<タブ>プラン」にする。ログインしていなければ、4 つ目が out
ObjC.import('Foundation');

function run() {
  const text = $.NSString.alloc.initWithDataEncoding($.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile, $.NSUTF8StringEncoding).js;
  const { account } = JSON.parse(text).result;
  if (!account) return '\t\t\tout';
  // 個人のプランでは、ワークスペース名が無い
  const { email, workspaceName, planType } = account;
  const plan = planType && planType !== 'unknown' && (planType[0].toUpperCase() + planType.slice(1)).replaceAll('_', ' ');
  return [email, workspaceName, plan].map((one) => (one || '').replace(/\s+/g, ' ')).join('\t');
}
