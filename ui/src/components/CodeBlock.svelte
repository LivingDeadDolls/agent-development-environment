<script lang="ts">
  import CopyButton from './CopyButton.svelte';

  /** シェルで動かす文字（コマンドや、その出力）と、コピーのボタン。コマンドを見せる所は、どこもこれを使う。打ってもらう欄は ValueField の code。 */
  let { text, label, copied, oncopy }: { text: string; label: string; copied: string; oncopy: () => Promise<void> } = $props();
</script>

<div>
  <pre><code>{text}</code></pre>
  <CopyButton {label} {copied} onclick={oncopy} />
</div>

<style>
  div {
    display: flex;
    align-items: start;
    padding-inline-end: var(--space-1);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
  }

  /* 1 行のときに、縦の真ん中 */
  div > :global(button) {
    margin-block-start: 3px;
  }

  pre {
    flex: 1;
    overflow: auto;
    max-height: 200px;
    margin: 0;
    padding: var(--space-2) var(--space-3);
    font-family: ui-monospace, Menlo, monospace;
    font-size: var(--text-m);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }

  code {
    font: inherit;
  }
</style>
