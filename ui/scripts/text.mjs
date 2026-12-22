import { parse } from 'svelte/compiler';
import ts from 'typescript';

const ATTRIBUTES = new Set(['title', 'aria-label', 'aria-description', 'placeholder', 'alt']);
const JAPANESE = /[\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Han}]/u;
const LETTER = /\p{L}/u;
const FIX = 'messages/ja.ftl に足し、t(\'キー\') で引く';
const lineOf = (source, index) => source.slice(0, index).split('\n').length;

/** Svelte と HTML に直に書かれた文章（英語も含む）。プラグインのページの HTML も同じ見方で読める。 */
export function markupProse(path, source) {
  // doctype は Svelte の構文に無いので、行をずらさずに消す
  const { fragment } = parse(source.replace(/<!doctype[^>]*>/i, (s) => ' '.repeat(s.length)), { modern: true });
  const problems = [];
  const report = (node, text) => problems.push(`${path}:${lineOf(source, node.start)}: 「${text.trim()}」が直に書かれている。${FIX}`);
  walk(fragment, (node) => {
    if (node.type === 'Text' && LETTER.test(node.data)) report(node, node.data);
    if (node.type === 'Attribute') {
      const parts = Array.isArray(node.value) ? node.value : [node.value];
      if (ATTRIBUTES.has(node.name)) for (const p of parts) if (p?.type === 'Text' && LETTER.test(p.data)) report(p, p.data);
      // ほかの属性（class など）の文字は、人に見せる文ではない
      return parts.filter((p) => p?.type === 'ExpressionTag');
    }
  });
  return problems;
}

/** TS と、Svelte の式・script に直に書かれた日本語の文字列。 */
export function scriptProse(path, source) {
  const code = path.endsWith('.svelte') ? scriptsOf(source) : source;
  const file = ts.createSourceFile(path, code, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
  const problems = [];
  const visit = (node) => {
    const literal = ts.isStringLiteralLike(node) || ts.isTemplateHead(node) || ts.isTemplateMiddleOrTemplateTail(node);
    if (literal && JAPANESE.test(node.text)) problems.push(`${path}:${lineOf(code, node.getStart())}: 「${node.text}」が直に書かれている。${FIX}`);
    ts.forEachChild(node, visit);
  };
  visit(file);
  return problems;
}

/** script と式だけを残す。ほかは空白にするので、行は変わらない。 */
function scriptsOf(source) {
  const ast = parse(source, { modern: true });
  const keep = [ast.instance?.content, ast.module?.content].filter(Boolean);
  walk(ast.fragment, (node) => {
    if (node.type === 'ExpressionTag') keep.push(node.expression);
  });
  const out = [...source.replace(/[^\n]/g, ' ')];
  for (const { start, end } of keep) {
    for (let i = start; i < end; i++) out[i] = source[i];
    out[end] = out[end] === '\n' ? '\n' : ';';
  }
  return out.join('');
}

/** 構文木を上から訪ねる。visit が配列を返したら、子の代わりにそれを訪ねる。 */
function walk(node, visit) {
  const next = visit(node) ?? Object.values(node).flat();
  for (const child of next) if (child && typeof child === 'object' && typeof child.type === 'string') walk(child, visit);
}
