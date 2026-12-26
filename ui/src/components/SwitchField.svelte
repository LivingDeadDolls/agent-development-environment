<script lang="ts">
  import Switch from './Switch.svelte';

  /** 見出しの付いたスイッチ。ダイアログの 1 行に置く。 */
  let { label, checked = $bindable(), disabled = false }: { label: string; checked: boolean; disabled?: boolean } = $props();
</script>

<div>
  <span>{label}</span>
  <Switch {label} {checked} {disabled} onchange={(on) => (checked = on)} />
</div>

<style>
  div {
    display: flex;
    gap: var(--space-3);
    align-items: center;
    justify-content: space-between;
  }
</style>
