import assert from 'node:assert/strict';
import { test } from 'node:test';
import { parseMarkdown, textsOf } from './markdown.ts';
import { steady } from './unfinished.ts';

const WRITTEN = `## 変えた所

直しました。**戻り先**を \`next\` から読みます。詳しくは [src/login.ts](src/login.ts:3) と ![絵](a.png) を見てください。

変えたのは、次の 3 つです:
- **1 つ目**: \`a_b\` を *斜め* に
  - 中の行 1 * 2
- [x] 済み
- [ ] まだ

1. 番号
2. 番号 & 記号 &amp; \\*星\\*

> 引用した ~~文~~

| 名前 | 数 |
| --- | --: |
| \`a\` | **3** |
| b | 12 |

\`\`\`ts
const a = \`x\`;
// \`\` ではない
\`\`\`

10. 番号の大きい手順

    \`\`\`sh
    echo **a**

    echo b
    \`\`\`
    すぐ後に続く \`文\` です

> 引用の中:
> \`\`\`js
> let a;
> \`\`\`

---

終わりです。
`;

test('1 文字ずつ届いても、まとまりの種類が変わらず、見えた文字が消えない', () => {
  const all = parseMarkdown(WRITTEN);
  const shown = (blocks: typeof all) => textsOf(blocks).filter(Boolean).join('\n');
  const whole = shown(all);
  for (let i = 1; i <= WRITTEN.length; i++) {
    const part = parseMarkdown(steady(WRITTEN.slice(0, i)));
    const at = JSON.stringify(WRITTEN.slice(Math.max(0, i - 30), i));
    assert.deepEqual(part.map(({ type }) => type), all.slice(0, part.length).map(({ type }) => type), at);
    assert.ok(whole.startsWith(shown(part)), `${at}\n見えているもの: ${JSON.stringify(shown(part).slice(-40))}`);
  }
});

test('行き先の途中のリンクは、文字だけを見せる', () => {
  assert.equal(steady('詳しくは [ここ](https://exa'), '詳しくは ここ');
  assert.equal(steady('絵 ![名前](https://exa'), '絵 ');
  assert.equal(steady('値は a[0]'), '値は a[0]');
});

test('コードの中と、書き終わった所は、書かれたとおりに残す', () => {
  for (const text of ['```ts\nconst a = b ** c;\n*', '`a**b` と c', '| a | b |\n|---|---|\n| 1 | 2 |', 'a * b = c']) assert.equal(steady(text), text);
});
