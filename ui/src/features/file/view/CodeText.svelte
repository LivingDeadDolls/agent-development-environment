<script lang="ts">
  /** 色分けしたコード。lang は、コードブロックに書いた名前か、拡張子。色の部品は、使うときに読み込み、それまでは文字だけを出す。 */
  let { lang, text }: { lang: string; text: string } = $props();
  let parts = $state.raw<{ text: string; kind: string }[]>([]);
  $effect(() => {
    const [name, source] = [lang, text];
    let gone = false;
    parts = [];
    if (name) void import('./code.ts').then(({ paint }) => paint(name, source)).then((painted) => gone || (parts = painted)).catch(() => {});
    return () => (gone = true);
  });
</script>

{#if parts.length}{#each parts as part, i (i)}{#if part.kind}<span class={part.kind}>{part.text}</span>{:else}{part.text}{/if}{/each}{:else}{text}{/if}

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
