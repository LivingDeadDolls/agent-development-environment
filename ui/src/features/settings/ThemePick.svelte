<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import Icon from '../../components/Icon.svelte';
  import PickDialog from '../../components/PickDialog.svelte';
  import Swatches from '../../components/Swatches.svelte';
  import type { Choice } from './theme-choices.ts';

  /** 配色を選ぶ欄。押すと、色の見本と名前の一覧から、打って探せる。 */
  let { label, options, now, onPick }: { label: string; options: Choice[]; now: string; onPick: (value: string) => void } = $props();
  const t = getTranslate();
  let picking = $state(false);
  let typed = $state('');

  // 選んでいた配色が無くなっていれば、標準の色になっている
  const chosen = $derived(options.find(({ value }) => value === now) ?? options[0]);
  const rows = $derived(
    options
      .filter((option) => option.label.toLowerCase().includes(typed.trim().toLowerCase()))
      .map(({ value, label, colors }) => ({ id: value, label, colors, icon: value === chosen.value ? ('check' as const) : ('eye' as const) })),
  );
  function open() {
    typed = '';
    picking = true;
  }
</script>

<button type="button" aria-haspopup="dialog" aria-label="{label}: {chosen.label}" onclick={open}>
  <span>{chosen.label}</span>
  {#if chosen.colors.length}<Swatches colors={chosen.colors} />{/if}
  <Icon name="chevron-down" size={14} />
</button>
{#if picking}
  <PickDialog
    {label}
    bind:value={typed}
    groups={[{ title: '', rows }]}
    none={t('palette-none')}
    onPick={({ id }) => {
      picking = false;
      onPick(id);
    }}
    onClose={() => (picking = false)}
  />
{/if}

<style>
  /* SelectField の inline とそろえる */
  button {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    box-sizing: border-box;
    width: 240px;
    max-width: 100%;
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
    color: var(--muted);
    text-align: start;
  }

  span {
    flex: 1;
    overflow: hidden;
    color: var(--fg);
    font-size: var(--text-m);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
