import { children, isRaw, lineOf, parseMarkup } from './strings.mjs';

const VISIBLE = new Set(['title', 'aria-label', 'aria-description', 'placeholder', 'alt']);
const JAPANESE = /[\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Han}]/u;
const LETTER = /\p{L}/u;
const AGENT = /claude|codex|gemini/i;
/** エージェントの名前を知っていてよい所 */
const KNOWS_AGENTS = /^(crates\/adapter-claude|plugins)\//;

const prose = (path, line, text) =>
  `${path}:${line}: 「${text.trim()}」が直に書かれている。messages/ja.ftl に足し、画面は t('キー')、Rust は phrases::名前() で呼ぶ`;

/** コードの文字列に書かれた日本語。 */
export const japanese = (strings) => strings.filter((s) => JAPANESE.test(s.text)).map((s) => prose(s.path, s.line, s.text));

/** コードの文字列に書かれたエージェントの名前。 */
export const agentNames = (strings) =>
  strings
    .filter((s) => AGENT.test(s.text) && !KNOWS_AGENTS.test(s.path))
    .map((s) => `${s.path}:${s.line}: エージェント名「${s.text}」が書かれている。名前で分岐せず、AgentAdapter の実装（adapter か plugins/）に移す`);

/** 式の値になりうる文字列（{ start, text }）。比較の相手や関数の引数は、値にならないので含まない。 */
function results(e) {
  if (e.type === 'Literal') return typeof e.value === 'string' ? [{ start: e.start, text: e.value }] : [];
  if (e.type === 'TemplateLiteral') return [...e.quasis.map((q) => ({ start: q.start, text: q.value.cooked })), ...e.expressions.flatMap(results)];
  if (e.type === 'ConditionalExpression') return [...results(e.consequent), ...results(e.alternate)];
  if (e.type === 'LogicalExpression' || (e.type === 'BinaryExpression' && e.operator === '+')) return [...results(e.left), ...results(e.right)];
  // 型だけの包み（as・satisfies・!）は外して見る
  return e.expression ? results(e.expression) : [];
}

function attributeText(element, name) {
  const value = element.attributes?.find((a) => a.name === name)?.value;
  const [part] = [value].flat();
  return part?.data ?? part?.expression?.value;
}
/** `<input type="submit" value="…">` の value は、ボタンの文字として見える。 */
const isButton = (node) => node.name === 'input' && ['submit', 'button', 'reset'].includes(attributeText(node, 'type'));

/**
 * Svelte と HTML の、画面に出る所に直に書かれた文章（英語も含む）。
 * 変数を通したものは見つからない（日本語なら japanese が、描く場面があれば untranslated.test.ts が見つける）。
 */
export function visibleText(path, source) {
  const { ast, text } = parseMarkup(source);
  const problems = [];
  const visit = (node, parent) => {
    if (isRaw(node) || node.type === 'StyleDirective') return;
    const shown = node.type === 'Text' ? [{ start: node.start, text: node.data }] : ['ExpressionTag', 'HtmlTag'].includes(node.type) ? results(node.expression) : [];
    for (const s of shown) if (LETTER.test(s.text)) problems.push(prose(path, lineOf(text, s.start), s.text));
    // 見えない属性（class など）の文字は文章ではない
    const shows = () => VISIBLE.has(node.name) || (node.name === 'value' && isButton(parent));
    if (node.type !== 'Attribute' || shows()) children(node).forEach((child) => visit(child, node));
  };
  visit(ast.fragment);
  return problems;
}
