<script lang="ts">
  /** 見出しの付いた、何行も打てる欄。 */
  let { label, value = $bindable(), placeholder, rows = 4 }: { label: string; value: string; placeholder?: string; rows?: number } = $props();
  const id = $props.id();
</script>

<div>
  <label for={id}>{label}</label>
  <textarea {id} bind:value {placeholder} {rows} autocapitalize="off" autocorrect="off" spellcheck={false}></textarea>
</div>

<style>
  div {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  /* 横に広げない。広げると、見出しの右の余白を押しても、欄に入る */
  label {
    align-self: flex-start;
    color: var(--muted);
    font-size: var(--text-s);
    line-height: 1.5;
  }

  textarea {
    padding: 6px var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    outline: none;
    background: var(--bg);
    color: inherit;
    font: inherit;
    font-size: var(--text-xl);
    line-height: 1.5;
    resize: vertical;
  }

  textarea:focus {
    border-color: var(--focus);
  }
</style>
