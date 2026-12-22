import { FluentParser, Visitor } from '@fluent/syntax';

// 1 語だけのキーは、ほかの用途の文字列（アイコンの名前など）と見分けられない
const KEY = /^[a-z][a-z0-9]*(-[a-z0-9]+)+$/;
const ARG = /^[a-z][a-z0-9]*$/;

/**
 * .ftl を読む。戻り値は { path, messages, terms, references, problems }。
 * messages はキー → 差し込む値の名前、terms は term の名前（`-` を除く）、references は文が使っている term。
 */
export function readFtl(path, source) {
  const table = { path, messages: new Map(), terms: new Set(), references: [], problems: [] };
  for (const entry of new FluentParser().parse(source).body) {
    const report = (text) => table.problems.push(`${path}:${source.slice(0, entry.span.start).split('\n').length}: ${text}`);
    if (entry.type === 'Junk') report(`読めない。${entry.annotations.map((a) => a.message).join(' ')}`);
    if (entry.type !== 'Message' && entry.type !== 'Term') continue;
    const { name } = entry.id;
    const found = scan(entry);
    // Rust の Fluent は、同じ名前の文と term を区別しない（後のものが前のものを消す）
    if (table.messages.has(name) || table.terms.has(name)) report(`${name} が 2 回ある（term の -${name} も同じ名前とみなす）。片方の名前を変える`);
    if (found.attributes.size) report(`${name} が属性 ${[...found.attributes].join('・')} を参照している。属性は使わないので、文を分ける`);
    if (entry.attributes.length) report(`${name} に属性がある。上書きすると消えるので、別のキーに分ける`);
    if (entry.type === 'Message' && !KEY.test(name)) report(`${name} は「場所-内容」の形（英小文字と数字を - でつなぐ）でない。名前を変える`);
    const odd = [...found.args].filter((a) => !ARG.test(a));
    if (odd.length) report(`${name} の差し込む値 ${odd.join('・')} は英小文字と数字だけでない。名前を変える`);
    if (found.numbers.size) report(`${name} に数の式 { ${[...found.numbers].join('・')} } がある。Rust と画面で書式が違うので、そのまま文字で書く。分岐は整数にする`);
    if (found.uneven) report(`${name} の行の字下げがそろっていない。Rust と画面で空白の数が変わるので、同じ深さにする`);
    if (found.functions.size) report(`${name} が関数 ${[...found.functions].join('・')} を使っている。Rust 側に無いので、値はコードで作って渡す`);
    if (found.messages.size) report(`${name} がほかの文 ${[...found.messages].join('・')} を参照している。使い回す言葉は term（-名前）にする`);
    if (entry.type === 'Term') {
      if (found.terms.size) report(`-${name} がほかの term を参照している。文の側で並べて使う`);
      if (found.args.size) report(`-${name} が値 ${[...found.args].join('・')} を使っている。term には渡らないので、文の側に書く`);
      table.terms.add(name);
    } else {
      table.messages.set(name, found.args);
      for (const term of found.terms) table.references.push({ key: name, term });
    }
  }
  return table;
}

function scan(entry) {
  const found = { args: new Set(), terms: new Set(), messages: new Set(), functions: new Set(), attributes: new Set(), numbers: new Set(), uneven: false };
  class Scan extends Visitor {
    visitVariableReference(n) {
      found.args.add(n.id.name);
    }
    visitTermReference(n) {
      found.terms.add(n.id.name);
      if (n.attribute) found.attributes.add(`-${n.id.name}.${n.attribute.name}`);
      this.genericVisit(n);
    }
    visitTextElement(n) {
      // 共通の字下げは読むときに除かれるので、残っていれば深さが違う
      if (/\n +/.test(n.value)) found.uneven = true;
    }
    visitVariant(n) {
      if (n.key.type === 'NumberLiteral' && n.key.value.includes('.')) found.numbers.add(`[${n.key.value}]`);
      this.genericVisit(n);
    }
    visitPlaceable(n) {
      if (n.expression.type === 'NumberLiteral') found.numbers.add(n.expression.value);
      this.genericVisit(n);
    }
    visitMessageReference(n) {
      found.messages.add(n.id.name);
    }
    visitFunctionReference(n) {
      found.functions.add(n.id.name);
      this.genericVisit(n);
    }
  }
  new Scan().visit(entry);
  return found;
}

/**
 * 言語ごとの表を突き合わせる。先頭が元にする言語（日本語）。
 * brand は全部の表に足す表。strings は画面のコードの文字列、phrases は Rust が使っている関数の名前。
 */
export function compare([base, ...others], brand, { strings, phrases }) {
  const problems = [];
  for (const { path, messages, terms, references } of [base, ...others]) {
    for (const name of brand.terms) {
      if (messages.has(name) || terms.has(name)) problems.push(`${path}: ${name} は ${brand.path} の term と同じ名前。変える`);
    }
    for (const { key, term } of references) {
      if (!terms.has(term) && !brand.terms.has(term)) problems.push(`${path}: ${key} が参照している -${term} が無い。足す`);
    }
    const used = new Set(references.map((r) => r.term));
    for (const term of terms) if (!used.has(term)) problems.push(`${path}: -${term} はどこでも使っていない。消す`);
  }
  for (const { path, messages } of others) {
    for (const [key, args] of base.messages) {
      const other = messages.get(key);
      if (!other) problems.push(`${path}: ${key} が無い。${base.path} から訳す`);
      else if (args.symmetricDifference(other).size) problems.push(`${path}: ${key} の差し込む値が ${base.path} と違う`);
    }
    for (const key of messages.keys()) if (!base.messages.has(key)) problems.push(`${path}: ${key} は ${base.path} に無い。消す`);
  }
  // 無いキーと足りない値は、画面は型、Rust はコンパイルで落ちる。ここでは使っていないキーだけを見る。
  // 画面のキーは変数や式で渡すこともあるので、どこかに同じ文字列があれば使っているとみなす
  const written = new Set(strings.map((s) => s.text));
  const called = new Set(phrases);
  for (const key of base.messages.keys()) if (!written.has(key) && !called.has(phraseName(key))) problems.push(`${base.path}: ${key} はどこでも使っていない。消す`);
  return problems;
}

const HEADER = '// messages/ja.ftl から `mise run gen` で作る。手で直さない';

/** 画面の t() に渡せる引数の全部。 */
export function tsCalls(messages) {
  const lines = [...messages].map(([key, args]) => {
    const fields = [...args].sort().map((a) => `${a}: string | number`);
    return `  | [key: '${key}'${fields.length ? `, args: { ${fields.join('; ')} }` : ''}]`;
  });
  return `${[HEADER, 'export type MessageCall =', ...lines].join('\n')};\n`;
}

/** Rust が使う関数。1 つの文に 1 つ。 */
export function rustPhrases(messages) {
  const functions = [...messages].map(([key, args]) => {
    const names = [...args].sort();
    // 値の名前が Rust の予約語（type など）でも関数にできるように、頭に arg_ を付ける
    const values = names.map((a) => `("${a}".into(), arg_${a})`).join(', ');
    return `pub fn ${phraseName(key)}(${names.map((a) => `arg_${a}: Arg`).join(', ')}) -> Message {\n    Message { key: "${key}".into(), args: [${values}].into() }\n}\n`;
  });
  const imports = [...messages.values()].some((args) => args.size) ? '{Arg, Message}' : 'Message';
  return [HEADER, `use kernel::${imports};\n`, ...functions].join('\n');
}

export const phraseName = (key) => key.replaceAll('-', '_');
