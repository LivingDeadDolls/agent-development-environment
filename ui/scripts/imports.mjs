import { children, parseMarkup } from './strings.mjs';

const TYPES = new Set(['ImportDeclaration', 'ExportNamedDeclaration', 'ExportAllDeclaration', 'ImportExpression', 'TSImportType']);

/** .svelte の中の import（型だけのもの・式の中のものも含む）を、読み込み先だけの TS にする。 */
export function importsOf(source) {
  const { ast } = parseMarkup(source);
  const targets = new Set();
  const visit = (node) => {
    const target = node.source ?? node.argument;
    if (TYPES.has(node.type) && typeof target?.value === 'string') targets.add(target.value);
    children(node).forEach(visit);
  };
  for (const part of [ast.instance, ast.module, ast.fragment]) if (part) visit(part);
  return [...targets].map((t) => `import ${JSON.stringify(t)};\n`).join('');
}
