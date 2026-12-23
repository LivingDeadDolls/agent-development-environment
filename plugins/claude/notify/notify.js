// Claude Code のフックから呼ばれ、macOS の通知を出す。引数は、通知の見出し（hooks.json に書く）。標準入力は、フックの JSON
ObjC.import('AppKit');

const text = (data) => ObjC.unwrap($.NSString.alloc.initWithDataEncoding(data, $.NSUTF8StringEncoding)) ?? '';
const env = (name) => ObjC.unwrap($.NSProcessInfo.processInfo.environment.objectForKey(name)) ?? '';

/** このアプリを見ている最中か。TASK_CLI の中には、アプリの実行ファイルのパスが書かれている */
function watching() {
  const front = ObjC.unwrap($.NSWorkspace.sharedWorkspace.frontmostApplication.bundleURL.path);
  return !!front && text($.NSData.dataWithContentsOfFile(env('TASK_CLI'))).includes(`${front}/`);
}

function run([title]) {
  const event = JSON.parse(text($.NSFileHandle.fileHandleWithStandardInput.readDataToEndOfFile));
  if (watching()) return;
  const body = (event.last_assistant_message ?? event.message ?? '').trim().slice(0, 200);
  const app = Application.currentApplication();
  app.includeStandardAdditions = true;
  app.displayNotification(body, { withTitle: `Claude Code: ${title}`, subtitle: event.cwd.split('/').pop() });
}
