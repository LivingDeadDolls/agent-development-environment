import ts from 'typescript';
import { lineOf } from './strings.mjs';

/** 画面が名前を付けて渡すのではない引数の型（Tauri が入れるものと、バイトのまま渡す中身） */
const INJECTED = new Set(['State', 'AppHandle', 'Request']);
const camel = (name) => name.replace(/_(\w)/g, (_, c) => c.toUpperCase());

/** Rust の `#[command]` の関数（名前 → 画面から渡す引数）。rustfmt で書き方がそろっている前提で読む。 */
export function rustCommands(source) {
  const functions = source.matchAll(/#\[command[^\]]*\]\s*pub (?:async )?fn (\w+)\(([^)]*)\)/g);
  return new Map(
    [...functions].map(([, name, args]) => [name, [...args.matchAll(/(\w+): &?(\w+)/g)].filter(([, , type]) => !INJECTED.has(type)).map(([, arg]) => camel(arg))]),
  );
}

/** 画面の `invoke('名前', { 引数 })`（{ path, line, name, args }）。 */
export function invocations(path, source) {
  const file = ts.createSourceFile(path, source, ts.ScriptTarget.Latest, true);
  const found = [];
  const visit = (node) => {
    if (ts.isCallExpression(node) && node.expression.getText() === 'invoke') {
      const [name, args] = node.arguments;
      found.push({ path, line: lineOf(source, node.getStart()), name: name.text, args: (args?.properties ?? []).map((p) => p.name.text) });
    }
    ts.forEachChild(node, visit);
  };
  visit(file);
  return found;
}

/** 画面の呼び出しと Rust のコマンドの食い違い。型では見つからず、動かすまで分からない。 */
export function compareCommands(commands, calls) {
  const show = (args) => [...args].sort().join(', ') || 'なし';
  return calls.flatMap(({ path, line, name, args }) => {
    const expected = commands.get(name);
    if (!expected) return [`${path}:${line}: コマンド ${name} が無い。apps/desktop/src/commands.rs と名前をそろえる`];
    if (show(expected) === show(args)) return [];
    return [`${path}:${line}: ${name} の引数が違う（画面: ${show(args)} / Rust: ${show(expected)}）。両方を一緒に直す`];
  });
}

/** Rust と画面に 1 つずつある、同じデータの形（[Rust のファイル, 名前, 画面のファイル, 名前, 画面が使わない項目…]）。足したらここにも足す。 */
export const SHAPES = [
  ['crates/task/src/model.rs', 'Project', 'ui/src/domain/workspace.ts', 'Project'],
  ['crates/task/src/model.rs', 'Task', 'ui/src/domain/workspace.ts', 'Task'],
  ['crates/task/src/making.rs', 'Making', 'ui/src/domain/workspace.ts', 'Making'],
  ['crates/task/src/making.rs', 'Plan', 'ui/src/domain/workspace.ts', 'Plan'],
  ['crates/task/src/making.rs', 'Launch', 'ui/src/domain/workspace.ts', 'Launch'],
  ['crates/app-core/src/making.rs', 'Branch', 'ui/src/domain/workspace.ts', 'Branch'],
  ['crates/task/src/model.rs', 'TaskChange', 'ui/src/domain/workspace.ts', 'TaskChange'],
  ['crates/task/src/model.rs', 'Board', 'ui/src/domain/workspace.ts', 'Board'],
  ['crates/layout/src/model.rs', 'Layout', 'ui/src/domain/layout.ts', 'Layout'],
  ['crates/layout/src/model.rs', 'Group', 'ui/src/domain/layout.ts', 'Group'],
  ['crates/layout/src/model.rs', 'Pane', 'ui/src/domain/layout.ts', 'Pane'],
  ['crates/layout/src/model.rs', 'Split', 'ui/src/domain/layout.ts', 'Split'],
  ['crates/layout/src/panel.rs', 'Panel', 'ui/src/domain/layout.ts', 'Panel'],
  ['crates/files/src/tree.rs', 'Entry', 'ui/src/domain/files.ts', 'Entry'],
  ['crates/files/src/tree.rs', 'Listing', 'ui/src/domain/files.ts', 'Listing'],
  ['crates/layout/src/model.rs', 'Content', 'ui/src/domain/layout.ts', 'Content'],
  ['crates/app-core/src/core.rs', 'Running', 'ui/src/domain/layout.ts', 'Running'],
  ['crates/app-core/src/ports.rs', 'Port', 'ui/src/domain/workspace.ts', 'Port'],
  ['crates/app-core/src/core.rs', 'Active', 'ui/src/domain/layout.ts', 'Active'],
  ['crates/app-core/src/core.rs', 'Opened', 'ui/src/domain/layout.ts', 'Opened'],
  ['crates/app-core/src/core.rs', 'LoadedConfig', 'ui/src/domain/config.ts', 'LoadedConfig'],
  ['crates/config/src/model.rs', 'Config', 'ui/src/domain/config.ts', 'Config'],
  ['crates/config/src/model.rs', 'General', 'ui/src/domain/config.ts', 'GeneralConfig'],
  ['crates/config/src/model.rs', 'Appearance', 'ui/src/domain/config.ts', 'AppearanceConfig'],
  ['crates/config/src/model.rs', 'Terminal', 'ui/src/domain/config.ts', 'TerminalConfig'],
  ['crates/config/src/model.rs', 'Tasks', 'ui/src/domain/config.ts', 'TasksConfig'],
  ['crates/config/src/model.rs', 'Editor', 'ui/src/domain/config.ts', 'EditorConfig'],
  ['crates/files/src/document.rs', 'Document', 'ui/src/domain/document.ts', 'Document'],
  ['crates/files/src/text.rs', 'Format', 'ui/src/domain/document.ts', 'Format'],
  ['crates/files/src/draft.rs', 'Draft', 'ui/src/domain/document.ts', 'Draft'],
  ['crates/app-core/src/documents.rs', 'FileData', 'ui/src/domain/document.ts', 'FileData'],
  ['crates/config/src/model.rs', 'Notifications', 'ui/src/domain/config.ts', 'NotificationsConfig'],
  ['crates/config/src/model.rs', 'Browser', 'ui/src/domain/config.ts', 'BrowserConfig'],
  ['crates/config/src/model.rs', 'Chat', 'ui/src/domain/config.ts', 'ChatConfig'],
  ['crates/config/src/model.rs', 'CustomTheme', 'ui/src/domain/config.ts', 'CustomTheme'],
  ['crates/config/src/model.rs', 'Changes', 'ui/src/domain/config.ts', 'ChangesConfig'],
  ['crates/changes/src/state.rs', 'File', 'ui/src/domain/changes.ts', 'ChangedFile'],
  ['crates/changes/src/state.rs', 'Sides', 'ui/src/domain/changes.ts', 'Sides'],
  ['crates/changes/src/state.rs', 'Upstream', 'ui/src/domain/changes.ts', 'Upstream'],
  ['crates/changes/src/state.rs', 'Base', 'ui/src/domain/changes.ts', 'Base'],
  ['crates/changes/src/state.rs', 'Doing', 'ui/src/domain/changes.ts', 'Doing'],
  ['crates/changes/src/state.rs', 'Changes', 'ui/src/domain/changes.ts', 'Changes'],
  ['crates/changes/src/state.rs', 'Discarded', 'ui/src/domain/changes.ts', 'Discarded'],
  ['crates/changes/src/state.rs', 'Commit', 'ui/src/domain/changes.ts', 'Commit'],
  ['crates/changes/src/state.rs', 'Branch', 'ui/src/domain/changes.ts', 'Branch'],
  ['crates/changes/src/diff.rs', 'Listing', 'ui/src/domain/patch.ts', 'Listing'],
  ['crates/changes/src/diff.rs', 'Patch', 'ui/src/domain/patch.ts', 'Patch'],
  ['crates/changes/src/diff.rs', 'Hunk', 'ui/src/domain/patch.ts', 'Hunk'],
  ['crates/app-core/src/notices.rs', 'Notice', 'ui/src/ports/host.ts', 'Notice'],
  ['crates/app-core/src/outside.rs', 'CommandLink', 'ui/src/ports/host.ts', 'CommandLink'],
  ['crates/app-core/src/web.rs', 'Page', 'ui/src/domain/page.ts', 'Page'],
  ['crates/app-core/src/commands/page_notes.rs', 'Note', 'ui/src/domain/page.ts', 'Note'],
  ['crates/app-core/src/web.rs', 'Picture', 'ui/src/domain/page.ts', 'Picture'],
  ['crates/app-core/src/web.rs', 'LinkPreview', 'ui/src/domain/page.ts', 'LinkPreview'],
  ['crates/browser/src/page.rs', 'Asking', 'ui/src/domain/page.ts', 'Asking'],
  ['crates/browser/src/page.rs', 'Saving', 'ui/src/domain/page.ts', 'Saving'],
  ['crates/browser/src/records.rs', 'Visit', 'ui/src/domain/page.ts', 'Visit'],
  ['crates/browser/src/page.rs', 'Rect', 'ui/src/domain/page.ts', 'Box'],
  ['crates/browser/src/page.rs', 'Hole', 'ui/src/domain/page.ts', 'Hole'],
  ['crates/app-core/src/shortcuts.rs', 'Shortcut', 'ui/src/domain/shortcut.ts', 'Shortcut'],
  ['crates/plugin/src/lib.rs', 'Row', 'ui/src/domain/plugin.ts', 'PluginRow'],
  ['crates/plugin/src/lib.rs', 'Card', 'ui/src/domain/plugin.ts', 'PluginCard'],
  ['crates/kernel/src/message.rs', 'Message', 'ui/src/domain/translate.ts', 'Message'],
  ['crates/message/src/lib.rs', 'Table', 'ui/src/domain/translate.ts', 'MessageTable'],
  ['crates/terminal/src/lib.rs', 'Front', 'ui/src/domain/layout.ts', 'Front', 'busy', 'foreground', 'changes', 'result', 'reports', 'output', 'prompt'],
  ['crates/terminal/src/pty.rs', 'Size', 'ui/src/ports/terminal.ts', 'TerminalSize'],
  ['crates/chat/src/checkpoint.rs', 'Plan', 'ui/src/domain/chat.ts', 'Plan'],
  ['crates/chat/src/checkpoint.rs', 'Planned', 'ui/src/domain/chat.ts', 'Planned'],
  ['crates/chat/src/checkpoint.rs', 'Work', 'ui/src/domain/chat.ts', 'Worked'],
  ['crates/chat/src/ports.rs', 'Numbered', 'ui/src/domain/chat.ts', 'Numbered'],
  ...['View', 'Waiting', 'Choice', 'Pick', 'Problem', 'Tool', 'Place', 'Detail', 'Step', 'Can', 'Usage', 'Cost', 'Compaction', 'Subagent', 'Quota', 'Permission', 'Allow', 'Question', 'Field'].map((name) => ['crates/chat/src/model.rs', name, 'ui/src/domain/chat.ts', name]),
  ['crates/chat/src/session/secret.rs', 'SecretAsk', 'ui/src/domain/chat.ts', 'SecretAsk'],
  ...['View', 'Waiting', 'Choice', 'Pick', 'Problem', 'Tool', 'Place', 'Detail', 'Step', 'Can', 'Compaction', 'Subagent', 'Quota', 'Permission', 'Allow', 'Question', 'Field'].map((name) => ['crates/chat/src/model.rs', name, 'ui/src/domain/chat.ts', name]),
  ...['Takes', 'Command'].map((name) => ['crates/chat/src/draft.rs', name, 'ui/src/domain/draft.ts', name]),
];

const fields = (source, start, field, rename = (name) => name) => {
  const body = source.match(new RegExp(`${start}\\b[^{;]*\\{([\\s\\S]*?)\\n\\}`))?.[1];
  return body === undefined ? null : [...body.matchAll(field)].map(([, name]) => rename(name));
};

/** 項目の名前の食い違い。片方だけ変えると、画面では黙って undefined になる。 */
export function compareShapes(shapes, read) {
  return shapes.flatMap(([rustPath, rustName, uiPath, uiName, ...unused]) => {
    const source = read(rustPath);
    // 引数の名前と違い、データの項目は Rust の名前のまま届く。camelCase になるのは、serde にそう書いたときだけ
    const renamed = new RegExp(`rename_all = "camelCase"\\)\\]\\s*(#\\[.*\\]\\s*)*pub struct ${rustName}\\b`).test(source);
    const rust = fields(source, `pub struct ${rustName}`, /^ {4}pub (\w+):/gm, renamed ? camel : undefined)?.filter((name) => !unused.includes(name));
    const ui = fields(read(uiPath), `export interface ${uiName}`, /^ {2}(\w+)\??:/gm);
    const show = (names) => names?.toSorted().join(', ') ?? '見つからない';
    return rust && show(rust) === show(ui) ? [] : [`${uiPath}: ${uiName} の項目が ${rustPath} の ${rustName} と違う（画面: ${show(ui)} / Rust: ${show(rust)}）。両方を一緒に直す`];
  });
}
