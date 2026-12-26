import { children, isRaw, lineOf, parseMarkup } from './strings.mjs';

/** 画面に出る属性。後半は components/ の部品が受け取るもの */
const VISIBLE = new Set(['title', 'data-tooltip', 'aria-label', 'aria-description', 'placeholder', 'alt', 'label', 'hint', 'submit', 'working', 'cancel']);
const JAPANESE = /[\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Han}]/u;
const LETTER = /\p{L}/u;

const prose = (path, line, text) =>
  `${path}:${line}: 「${text.trim()}」が直に書かれている。messages/ の ja.ftl と en.ftl に足し、画面は t('キー')、Rust は phrases::名前() で呼ぶ`;

/** コードの文字列に書かれた日本語。 */
export const japanese = (strings) => strings.filter((s) => JAPANESE.test(s.text)).map((s) => prose(s.path, s.line, s.text));

/** 標準のコードの文字列にある、エージェントのコマンドの名前（names）。大文字と小文字は区別しない。 */
export function agentNames(strings, names) {
  const programs = names.filter(Boolean);
  if (!programs.length) return [];
  const match = new RegExp(`(?<!\\w)(?:${programs.map(RegExp.escape).join('|')})(?!\\w)`, 'i');
  return strings
    .filter((s) => !s.path.startsWith('plugins/') && match.test(s.text))
    .map((s) => `${s.path}:${s.line}: 「${s.text.trim()}」にエージェントの名前がある。標準は、どのエージェントかで動きを変えない。plugins/ に置くか、どのプログラムでも使える口にする（ARCHITECTURE.md「標準かプラグインか」）`);
}

/**
 * 言語を変えても、前の言語のまま残る文。部品を作るときに 1 回だけ動く所（<script> の一番上）で引いていて、$derived でも関数の中でもないもの。
 */
export function frozenText(path, source) {
  const { ast, text } = parseMarkup(source);
  const problems = [];
  const visit = (node) => {
    const called = node.type === 'CallExpression' && node.callee.name;
    // $props() の既定値は、Svelte が計算し直す
    if (called === '$derived' || /Function/.test(node.type) || node.init?.callee?.name === '$props') return;
    if (called === 't' || called === 'format') problems.push(`${path}:${lineOf(text, node.start)}: ここで引いた文は、言語を変えても替わらない。$derived(…) で包むか、使う所で引く`);
    children(node).forEach(visit);
  };
  if (ast.instance) visit(ast.instance.content);
  return problems;
}

/** 式の値になりうる文字列（{ start, text }）。比較の相手や関数の引数は、値にならないので含まない。 */
function results(e) {
  if (e.type === 'Literal') return typeof e.value === 'string' ? [{ start: e.start, text: e.value }] : [];
  if (e.type === 'TemplateLiteral') return [...e.quasis.map((q) => ({ start: q.start, text: q.value.cooked })), ...e.expressions.flatMap(results)];
  if (e.type === 'ConditionalExpression') return [...results(e.consequent), ...results(e.alternate)];
  if (e.type === 'LogicalExpression' || (e.type === 'BinaryExpression' && e.operator === '+')) return [...results(e.left), ...results(e.right)];
  return [];
}

/**
 * Svelte と HTML の、画面に出る所に直に書かれた文章（英語も含む）。
 * 変数を通したものは見つからない（日本語なら japanese が、描く場面があれば untranslated.test.ts が見つける）。
 */
export function visibleText(path, source) {
  const { ast, text } = parseMarkup(source);
  const problems = [];
  const visit = (node) => {
    if (isRaw(node) || node.type === 'StyleDirective') return;
    const shown = node.type === 'Text' ? [{ start: node.start, text: node.data }] : ['ExpressionTag', 'HtmlTag'].includes(node.type) ? results(node.expression) : [];
    for (const s of shown) if (LETTER.test(s.text)) problems.push(prose(path, lineOf(text, s.start), s.text));
    // 見えない属性（class など）の文字は文章ではない
    if (node.type !== 'Attribute' || VISIBLE.has(node.name)) children(node).forEach(visit);
  };
  visit(ast.fragment);
  return problems;
}
