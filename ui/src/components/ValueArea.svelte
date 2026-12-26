<script lang="ts">
  import TextArea from './TextArea.svelte';

  /** 文章を書く、幅いっぱいの欄。書いた分だけ伸びる。打ち終えると commit が呼ばれ、終わったら、そのときの value に合わせ直す（ValueField と同じ）。 */
  let { label, value, placeholder, commit }: { label: string; value: string; placeholder: string; commit: (text: string) => Promise<void> } = $props();
  /** 打っている途中のもの */
  let typed = $state<string | null>(null);

  async function onchange() {
    if (typed !== null) await commit(typed);
    typed = null;
  }
</script>

<div><TextArea {label} {placeholder} bind:value={() => typed ?? value, (text) => (typed = text)} {onchange} /></div>

<style>
  /* ValueField とそろえる */
  div {
    padding: 6px var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
    font-size: var(--text-m);
  }

  div:focus-within {
    border-color: var(--focus);
  }
</style>
