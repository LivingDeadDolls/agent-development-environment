import ts from 'typescript';
import { lineOf } from './strings.mjs';

/** 画面が渡すのではなく、Tauri が入れる引数の型 */
const INJECTED = new Set(['State', 'AppHandle']);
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
