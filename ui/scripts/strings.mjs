import { parse } from 'svelte/compiler';
import ts from 'typescript';

/** コードに書かれた文字列（{ path, line, text }）を構文木から取り出す。コメントは含まない。 */
export function stringsOf(path, source) {
  return /\.(svelte|html)$/.test(path) ? markupStrings(path, source) : scriptStrings(path, source);
}

function scriptStrings(path, source, lineOffset = 0) {
  const file = ts.createSourceFile(path, source, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
  const found = [];
  const visit = (node) => {
    if (ts.isStringLiteralLike(node) || ts.isTemplateHead(node) || ts.isTemplateMiddleOrTemplateTail(node)) {
      found.push({ path, line: lineOffset + lineOf(source, node.getStart()), text: node.text });
    }
    ts.forEachChild(node, visit);
  };
  visit(file);
  return found;
}

function markupStrings(path, source) {
  const { ast, text } = parseMarkup(source);
  const found = [];
  const push = (node, value) => found.push({ path, line: lineOf(text, node.start), text: value });
  const visit = (node, parent) => {
    // 式は script と同じ構文木（ESTree）で入っている。ブロック・ディレクティブ・属性の中も同じ
    if (node.type === 'Literal' && typeof node.value === 'string') push(node, node.value);
    if (node.type === 'TemplateElement') push(node, node.value.cooked ?? node.value.raw);
    if (node.type === 'Text' && parent.type === 'Attribute') push(node, node.data);
    if (isRaw(node)) {
      // HTML の中の <script> は、Svelte では中身が文字のまま残る
      if (node.name === 'script') for (const t of node.fragment.nodes) found.push(...scriptStrings(path, t.data, lineOf(text, t.start) - 1));
      return;
    }
    children(node).forEach((child) => visit(child, node));
  };
  for (const part of [ast.instance, ast.module, ast.fragment]) if (part) visit(part, ast);
  return found;
}

/** Svelte と HTML を同じ構文木にする。doctype は Svelte の構文に無いので、位置をずらさずに消す。 */
export function parseMarkup(source) {
  const text = source.replace(/<!doctype[^>]*>/i, (s) => ' '.repeat(s.length));
  return { text, ast: parse(text, { modern: true }) };
}

export const isRaw = (node) => node.type === 'RegularElement' && ['script', 'style'].includes(node.name);

export const children = (node) =>
  Object.values(node)
    .flat()
    .filter((v) => v && typeof v === 'object' && typeof v.type === 'string');

export const lineOf = (source, index) => source.slice(0, index).split('\n').length;
