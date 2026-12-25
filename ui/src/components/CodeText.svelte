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

  /** 色の付いた文字を並べる。何百もあるので、1 つずつを Svelte に描かせない。変わっていない所は残す（選んでいる文字が消えないように）。 */
  function fill(el: HTMLElement) {
    const before = [...el.childNodes];
    parts.forEach(({ text, kind }, i) => {
      const old = before[i];
      if (old && (old instanceof HTMLElement ? old.className : '') === kind) {
        if (old.textContent !== text) old.textContent = text;
        return;
      }
      const made = kind ? Object.assign(document.createElement('span'), { className: kind, textContent: text }) : document.createTextNode(text);
      if (old) old.replaceWith(made);
      else el.append(made);
    });
    before.slice(parts.length).forEach((old) => old.remove());
  }
</script>

{#if painted.parts.length}<span class="painted" {@attach fill}></span>{:else}{source}{/if}

<style>
  .painted :global(.tok-keyword),
  .painted :global(.tok-operator) {
    color: var(--syntax-keyword);
  }

  .painted :global(.tok-string),
  .painted :global(.tok-string2) {
    color: var(--syntax-string);
  }

  .painted :global(.tok-number),
  .painted :global(.tok-bool),
  .painted :global(.tok-atom),
  .painted :global(.tok-literal) {
    color: var(--syntax-constant);
  }

  .painted :global(.tok-typeName),
  .painted :global(.tok-className),
  .painted :global(.tok-namespace) {
    color: var(--syntax-type);
  }

  .painted :global(.tok-propertyName),
  .painted :global(.tok-labelName) {
    color: var(--syntax-property);
  }

  .painted :global(.tok-comment),
  .painted :global(.tok-meta) {
    color: var(--muted);
  }

  .painted :global(.tok-inserted) {
    color: var(--done);
  }

  .painted :global(.tok-deleted) {
    color: var(--err);
  }
</style>
