<script lang="ts">
  import { getPlugins, getSettings, getTranslate } from '../../app/context.ts';
  import Icon from '../../components/Icon.svelte';
  import PickDialog from '../../components/PickDialog.svelte';
  import Swatches from '../../components/Swatches.svelte';
  import type { CustomTheme } from '../../domain/config.ts';
  import { choicesFor, CHOSEN } from './theme-choices.ts';

  /** ライトかダークのときの配色を選ぶ欄。押すと、色の見本と名前の一覧から、打って探せる。 */
  let { label, base }: { label: string; base: CustomTheme['base'] } = $props();
  const t = getTranslate();
  const settings = getSettings();
  const installed = getPlugins();
  let picking = $state(false);
  let typed = $state('');

  const options = $derived(choicesFor(t, base, settings.config.themes, installed.all));
  // 選んでいた配色が無くなっていれば、標準の色になっている
  const now = $derived(options.find(({ value }) => value === settings.config.appearance[CHOSEN[base]]) ?? options[0]);
  const rows = $derived(
    options
      .filter((option) => option.label.toLowerCase().includes(typed.trim().toLowerCase()))
      .map(({ value, label, colors }) => ({ id: value, label, colors, icon: value === now.value ? ('check' as const) : ('eye' as const) })),
  );
  function open() {
    typed = '';
    picking = true;
  }
</script>

<button type="button" aria-haspopup="dialog" aria-label="{label}: {now.label}" onclick={open}>
  <span>{now.label}</span>
  <Swatches colors={now.colors} />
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
      void settings.set('appearance', { [CHOSEN[base]]: id });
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
