import { children, isRaw, lineOf, parseMarkup } from './strings.mjs';

const VISIBLE = new Set(['title', 'aria-label', 'aria-description', 'placeholder', 'alt']);
const JAPANESE = /[\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Han}]/u;
const LETTER = /\p{L}/u;
const AGENT = /claude|codex|gemini/i;
/** エージェントの名前を知っていてよい所 */
const KNOWS_AGENTS = /^(crates\/adapter-claude|plugins)\//;

const prose = (path, line, text) =>
  `${path}:${line}: 「${text.trim()}」が直に書かれている。messages/ja.ftl に足し、画面は t('キー')、Rust は Message::new("キー") で渡す`;

/** コードの文字列に書かれた日本語。 */
export const japanese = (strings) => strings.filter((s) => JAPANESE.test(s.text)).map((s) => prose(s.path, s.line, s.text));

/** コードの文字列に書かれたエージェントの名前。 */
export const agentNames = (strings) =>
  strings
    .filter((s) => AGENT.test(s.text) && !KNOWS_AGENTS.test(s.path))
    .map((s) => `${s.path}:${s.line}: エージェント名「${s.text}」が書かれている。名前で分岐せず、AgentAdapter の実装（adapter か plugins/）に移す`);

/** Svelte と HTML の、画面に出る所に直に書かれた文章（英語も含む）。 */
export function visibleText(path, source) {
  const { ast, text } = parseMarkup(source);
  const problems = [];
  const visit = (node) => {
    if (isRaw(node)) return;
    if (node.type === 'Text' && LETTER.test(node.data)) problems.push(prose(path, lineOf(text, node.start), node.data));
    // 見えない属性（class など）の文字は文章ではない
    const hidden = node.type === 'Attribute' && !VISIBLE.has(node.name);
    children(node).forEach((child) => hidden && child.type === 'Text' || visit(child));
  };
  visit(ast.fragment);
  return problems;
}
