<script lang="ts">
  /** 1 行の検索欄。label は読み上げの名前で、空のときに薄く出す文字にもなる。 */
  let { label, value = $bindable() }: { label: string; value: string } = $props();
</script>

<input type="search" bind:value placeholder={label} aria-label={label} autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck={false} />

<style>
  input {
    flex: 1;
    min-width: 0;
    padding: var(--space-1) 10px;
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    outline: none;
    appearance: none;
    background: var(--panel);
    color: inherit;
    font: inherit;
    font-size: var(--text-m);
    line-height: 16px;
  }

  input:focus {
    border-color: var(--accent);
  }
</style>
