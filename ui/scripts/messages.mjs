import { FluentParser, Visitor } from '@fluent/syntax';

/**
 * .ftl を読む。戻り値は { messages: キー → { args, refs }, problems }。
 * args は差し込む値、refs は参照しているほかの文と term（`-app` の形）。
 */
export function readFtl(path, source) {
  const messages = new Map();
  const problems = [];
  const resource = new FluentParser().parse(source);
  const at = (node) => `${path}:${source.slice(0, node.span.start).split('\n').length}`;
  for (const entry of resource.body) {
    if (entry.type === 'Junk') problems.push(`${at(entry)}: 読めない。${entry.annotations.map((a) => a.message).join(' ')}`);
    if (entry.type !== 'Message' && entry.type !== 'Term') continue;
    const key = (entry.type === 'Term' ? '-' : '') + entry.id.name;
    if (messages.has(key)) problems.push(`${at(entry)}: ${key} が 2 回ある。片方を消す`);
    if (entry.attributes.length) problems.push(`${at(entry)}: ${key} に属性がある。上書きすると消えるので、別のキーに分ける`);
    messages.set(key, collect(entry));
  }
  return { messages, problems };
}

function collect(entry) {
  const args = new Set();
  const refs = new Set();
  class Refs extends Visitor {
    visitVariableReference(n) {
      args.add(n.id.name);
    }
    visitMessageReference(n) {
      refs.add(n.id.name);
    }
    visitTermReference(n) {
      refs.add(`-${n.id.name}`);
    }
  }
  new Refs().visit(entry);
  return { args, refs };
}

/**
 * 言語ごとの表を、元にする言語（日本語）と突き合わせる。
 * tables は { path, messages }[] で、先頭が元。shared は全部の表が使える term、used はコードが使っているキー → 場所。
 */
export function compare([base, ...others], shared, used) {
  const problems = [];
  for (const { path, messages } of [base, ...others]) {
    for (const [key, { refs }] of messages) {
      for (const ref of refs) if (!messages.has(ref) && !shared.has(ref)) problems.push(`${path}: ${key} が参照している ${ref} が無い`);
    }
  }
  for (const { path, messages } of others) {
    for (const [key, { args }] of base.messages) {
      const other = messages.get(key);
      if (!other) problems.push(`${path}: ${key} が無い。${base.path} から訳す`);
      else if (args.symmetricDifference(other.args).size) problems.push(`${path}: ${key} の差し込む値が ${base.path} と違う`);
    }
    for (const key of messages.keys()) if (!base.messages.has(key)) problems.push(`${path}: ${key} は ${base.path} に無い。消す`);
  }
  for (const [key, where] of used) if (!base.messages.has(key)) problems.push(`${where}: ${key} が ${base.path} に無い。足す`);
  for (const key of base.messages.keys()) if (!used.has(key)) problems.push(`${base.path}: ${key} はどこでも使っていない。消す`);
  return problems;
}

const USES = [/\bt\(\s*'([^']+)'/g, /Message::new\(\s*"([^"]+)"/g];

/** コードが使っているキー → 最初に見つけた場所。files は { path, text }[]。 */
export function usedKeys(files) {
  const used = new Map();
  for (const { path, text } of files) {
    for (const re of USES) for (const [, key] of text.matchAll(re)) if (!used.has(key)) used.set(key, path);
  }
  return used;
}

/** 画面のコードが使う型。 */
export function keyTypes(messages) {
  const lines = [...messages].map(([key, { args }]) => {
    const fields = [...args].sort().map((a) => `'${a}': string | number`);
    return `  '${key}': ${fields.length ? `{ ${fields.join('; ')} }` : 'Record<never, never>'};`;
  });
  return ['// messages/ja.ftl から `mise run gen` で作る。手で直さない', 'export interface MessageArgs {', ...lines, '}', ''].join('\n');
}
