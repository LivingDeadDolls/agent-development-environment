import { posix } from 'node:path';
import { children, parseMarkup } from './strings.mjs';

const TYPES = new Set(['ImportDeclaration', 'ExportNamedDeclaration', 'ExportAllDeclaration', 'ImportExpression', 'TSImportType']);

/** .svelte の中の import（型だけのもの・式の中のものも含む）を、読み込み先だけの TS にする。 */
export function importsOf(source) {
  const { ast } = parseMarkup(source);
  const targets = new Set();
  const visit = (node) => {
    const target = node.source ?? node.argument;
    // 後ろは、式を含まないテンプレート（`./a.ts`）
    const path = target?.value ?? (target?.quasis?.length === 1 ? target.quasis[0].value.cooked : undefined);
    if (TYPES.has(node.type) && typeof path === 'string') targets.add(path);
    children(node).forEach(visit);
  };
  for (const part of [ast.instance, ast.module, ast.fragment]) if (part) visit(part);
  return [...targets].map((t) => `import ${JSON.stringify(t)};\n`).join('');
}

/** 読み込み先の `./A.svelte` を `./A.svelte-component` に変える。`./a.svelte`（a.svelte.ts の略）はそのまま。 */
export const toComponents = (file, source, components) =>
  source.replace(/(['"`])(\.{1,2}\/[^'"`\n]*\.svelte)\1/g, (all, quote, path) =>
    components.has(posix.join(posix.dirname(file), path)) ? `${quote}${path}-component${quote}` : all,
  );
