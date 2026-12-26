// claude -p --output-format json の返事（標準入力）から、ワークツリー名とブランチ名を 1 行ずつ出す。名前が無ければ、理由を標準エラー出力に出す
ObjC.import('Foundation');
ObjC.import('stdlib');

function run() {
  const text = $.NSString.alloc.initWithDataEncoding($.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile, $.NSUTF8StringEncoding).js;
  const { structured_output: names, result } = JSON.parse(text);
  // 名前ではないもの（断りの文など）は使わない
  if (names?.worktree && names.branch && /^[a-z0-9-]+$/.test(names.worktree) && /^[a-z0-9/-]+$/.test(names.branch)) return `${names.worktree}\n${names.branch}`;
  console.log(names ? JSON.stringify(names) : result);
  $.exit(1);
}
