import { children, lineOf, parseMarkup } from './strings.mjs';

/** 変数で書く値。0 と、形で決まるもの（50% など）と、親に合わせるものは直に書いてよい。 */
const RULES = [
  { property: /(^|-)(color|background|shadow)$|^(border|outline|fill|stroke)(-|$)/, value: /#[\da-f]{3,8}\b|\b(rgba?|hsla?|oklch|oklab|light-dark)\(/i, name: '色' },
  { property: /^(color|background|(border|background|outline)-color)$/, value: /^(?!inherit$|transparent$|none$|currentcolor$)[a-z]+$/i, name: '色' },
  { property: /^font(-size)?$/, value: /\d(px|r?em|pt)\b/, name: '文字の大きさ' },
  { property: /radius$/, value: /[1-9]\d*(px|r?em)\b/, name: '角丸' },
];
/** 部品の中だけで使う要素 */
const PARTS = { dialog: 'Dialog', input: 'TextField', select: 'SelectField', svg: 'Icon' };

/** 部品の CSS に直に書かれた値と、部品を使わずに書かれた要素。 */
export function styleProblems(path, source) {
  const { ast, text } = parseMarkup(source);
  const problems = [];
  const visit = (node) => {
    if (node.type === 'Declaration') {
      const rule = RULES.find((r) => r.property.test(node.property) && r.value.test(node.value));
      if (rule) problems.push(`${path}:${lineOf(text, node.start)}: ${rule.name}「${node.value}」が直に書かれている。ui/src/app.css の変数を使う（合うものが無ければ、そこに足す）`);
    }
    if (node.type === 'RegularElement' && PARTS[node.name] && !path.includes('/components/')) {
      problems.push(`${path}:${lineOf(text, node.start)}: <${node.name}> が直に書かれている。components/${PARTS[node.name]}.svelte を使う`);
    }
    if (node.type === 'RegularElement') {
      const title = node.attributes.find((a) => a.type === 'Attribute' && a.name === 'title');
      if (title) problems.push(`${path}:${lineOf(text, title.start)}: title を付けると、macOS 標準の説明が出る。data-tooltip を使う（components/Tooltip.svelte）`);
    }
    children(node).forEach(visit);
  };
  visit(ast.fragment);
  if (ast.css) visit(ast.css);
  return problems;
}
