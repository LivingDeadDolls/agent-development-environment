<script lang="ts">
  /** TeX の数式。MathML にして、WebKit に描かせる。読めない書き方なら、書いたままの文字を出す。display は、1 行を使う大きなもの。 */
  let { text, display }: { text: string; display: boolean } = $props();
  let box: HTMLElement;
  $effect(() => {
    const [source, large] = [text, display];
    let gone = false;
    box.textContent = source;
    void import('temml').then(({ default: temml }) => {
      if (gone) return;
      try {
        temml.render(source, box, { displayMode: large, throwOnError: true });
      } catch {
        box.textContent = source;
      }
    });
    return () => (gone = true);
  });
</script>

<span bind:this={box} class={{ display }}></span>

<style>
  span :global(math) {
    font-family: 'STIX Two Math', math;
  }

  .display {
    display: block;
    overflow-x: auto;
    margin-block: var(--space-2);
    text-align: center;
  }
</style>
