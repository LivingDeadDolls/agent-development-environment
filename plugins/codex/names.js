// codex exec --output-schema の返事（標準入力）から、ワークツリー名とブランチ名を 1 行ずつ出す。名前でなければ、返事を標準エラー出力に出す
ObjC.import('Foundation');
ObjC.import('stdlib');

function run() {
  const text = $.NSString.alloc.initWithDataEncoding($.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile, $.NSUTF8StringEncoding).js;
  const { worktree, branch } = JSON.parse(text);
  if (worktree && branch && /^[a-z0-9-]+$/.test(worktree) && /^[a-z0-9/-]+$/.test(branch)) return `${worktree}\n${branch}`;
  console.log(text);
  $.exit(1);
}
