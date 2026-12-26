// claude -p --output-format json の返事（標準入力）から、ワークツリー名とブランチ名を 1 行ずつ出す。名前が無ければ、理由を標準エラー出力に出す
ObjC.import('Foundation');
ObjC.import('stdlib');

/** 名前として使えるか。命名規則（rule）があれば、空白が無いことだけを見る（使えない文字は、アプリが直す） */
const isName = (name, rule, usual) => (rule ? /^\S{1,80}$/ : usual).test(name ?? '');

function run([folder, branch]) {
  const text = $.NSString.alloc.initWithDataEncoding($.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile, $.NSUTF8StringEncoding).js;
  const { structured_output: names, result } = JSON.parse(text);
  // 名前ではないもの（断りの文など）は使わない
  if (isName(names?.worktree, folder, /^[a-z0-9-]+$/) && isName(names?.branch, branch, /^[a-z0-9/-]+$/)) return `${names.worktree}\n${names.branch}`;
  console.log(names ? JSON.stringify(names) : result);
  $.exit(1);
}
