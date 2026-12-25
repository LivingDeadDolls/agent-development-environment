<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import type { Part } from './code.ts';

  /**
   * 色分けしたコード。lang は、コードブロックに書いた名前か、拡張子。色の部品は、使うときに読み込み、それまでは文字だけを出す。
   * 書かれている途中のコードは、付けた色を残したまま、続きを足す（届くたびに、色が消えて見えないように）。
   * near が false の間は、色を外す。色の数だけ要素が要るので、見えていない所の分まで持つと、長い会話で重くなる。
   */
  let { lang, text, near = true }: { lang: string; text: string; near?: boolean } = $props();
  /** 色を付けるまで待つ時間（ミリ秒）。続けて届く間と、速く送って通り過ぎる間は、付けない */
  const PACE = 120;
  // 親が読み直しただけで、中身が同じなら、付け直さない
  const name = $derived(lang);
  const source = $derived(text);
  const PLAIN = { name: '', text: '', parts: [] as Part[] };
  let painted = $state.raw(PLAIN);
  const parts = $derived(painted.name === name && source.startsWith(painted.text) ? [...painted.parts, { text: source.slice(painted.text.length), kind: '' }] : [{ text: source, kind: '' }]);

  let [busy, gone] = [false, false];
  onDestroy(() => (gone = true));
  /** 今の中身に、色を付ける。待つ間に変わったら、もう一度。 */
  async function paint() {
    if (busy) return;
    busy = true;
    while (name && near && !gone && (painted.name !== name || painted.text !== source)) {
      await new Promise((done) => setTimeout(done, PACE));
      if (!near || gone) break;
      const [lang, text] = [name, source];
      const parts = await import('./code.ts').then(({ paint }) => paint(lang, text)).catch(() => [{ text, kind: '' }]);
      if (near) painted = { name: lang, text, parts };
    }
    busy = false;
  }
  $effect(() => {
    void [name, source];
    if (near) untrack(() => void paint());
    // 文字を作り直すと、選んでいる所が消える
    else if (getSelection()?.isCollapsed !== false) painted = PLAIN;
  });
</script>

{#each parts as part, i (i)}{#if part.kind}<span class={part.kind}>{part.text}</span>{:else}{part.text}{/if}{/each}

<style>
  span:global(.tok-keyword),
  span:global(.tok-operator) {
    color: var(--syntax-keyword);
  }

  span:global(.tok-string),
  span:global(.tok-string2) {
    color: var(--syntax-string);
  }

  span:global(.tok-number),
  span:global(.tok-bool),
  span:global(.tok-atom),
  span:global(.tok-literal) {
    color: var(--syntax-constant);
  }

  span:global(.tok-typeName),
  span:global(.tok-className),
  span:global(.tok-namespace) {
    color: var(--syntax-type);
  }

  span:global(.tok-propertyName),
  span:global(.tok-labelName) {
    color: var(--syntax-property);
  }

  span:global(.tok-comment),
  span:global(.tok-meta) {
    color: var(--muted);
  }

  span:global(.tok-inserted) {
    color: var(--done);
  }

  span:global(.tok-deleted) {
    color: var(--err);
  }
</style>
