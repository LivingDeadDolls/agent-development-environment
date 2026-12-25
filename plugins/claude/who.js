// `claude auth status` の --text と --json の返事（標準入力に、この順で）を「メールアドレス<タブ>組織名<タブ>プラン」にする。ログインしていなければ、4 つ目が out
ObjC.import('Foundation');

function run() {
  const text = $.NSString.alloc.initWithDataEncoding($.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile, $.NSUTF8StringEncoding).js;
  const { loggedIn, email, orgName, subscriptionType } = JSON.parse(text.slice(text.search(/^\{/m)));
  if (!loggedIn) return '\t\t\tout';
  // 個人のものは、組織の名前が「<メールアドレス>'s Organization」になる。同じことを 2 度出さない
  const org = email && orgName?.includes(email) ? '' : orgName;
  // 「Login method: Claude Ultra account」。読めなければ、種類の名前を使う
  const plan = /^Login method: Claude (.+) account$/m.exec(text)?.[1] ?? (subscriptionType && subscriptionType[0].toUpperCase() + subscriptionType.slice(1));
  return [email, org, plan].map((one) => (one ?? '').replace(/\s+/g, ' ')).join('\t');
}
