<script lang="ts">
  import type { Snippet } from 'svelte';
  import { getSettings, getTranslate } from '../../app/context.ts';
  import Icon from '../../components/Icon.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import type { ConfigChange } from '../../domain/config.ts';
  import { placeOf } from './items.ts';

  /** 設定の項目 1 つ。左に名前と説明、右端に操作する部品。soon は、まだ使えない項目に付ける印の説明（乗せると出る）。item は、探して見せるときの名前（items.ts の Place）。標準から変えてある項目には、戻すボタンが付く。利用者やプラグインが付けた名前の行と、色の行には、必ず item を渡す（標準の項目と同じ名前だと、取り違える）。own は、そのプロジェクトだけの値の行（全体の値を戻すボタンは付けない）。 */
  let { label, item = label, detail, soon, own = false, children }: { label: string; item?: string; detail?: string; soon?: string; own?: boolean; children: Snippet } = $props();
  const t = getTranslate();
  const settings = getSettings();
  /** 変えてあれば、標準に戻す変更 */
  const reset = $derived.by(() => {
    const [section, name] = placeOf(t, item) ?? [];
    if (!section || own) return null;
    const [now, usual] = [settings.config, settings.usual].map((config) => (config as unknown as Record<string, Record<string, unknown>>)[section]?.[name]);
    // 並び（シェルの引数、状態の名前など）は、同じ中身でも別のものとして届く
    return JSON.stringify(now) === JSON.stringify(usual) ? null : { section: section as keyof ConfigChange, change: { [name]: usual } };
  });
</script>

<div class="row" data-item={item}>
  <div class="text">
    <b>{label}</b>
    {#if soon}<span role="img" aria-label={soon} data-tooltip={soon}><Icon name="circle-alert" size={14} /></span>{/if}
    {#if detail}<p>{detail}</p>{/if}
  </div>
  <div class="control">
    {#if reset}<IconButton icon="rotate-left" label={t('settings-reset', { name: label })} data-aside onclick={() => void settings.set(reset.section, reset.change)} />{/if}
    {@render children()}
  </div>
</div>

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2) var(--space-4);
    align-items: center;
    padding: var(--space-3) var(--space-4);
  }

  .text {
    flex: 1 1 96px;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .control {
    display: flex;
    flex: none;
    gap: var(--space-1);
    align-items: center;
    max-width: 100%;
  }

  /* キーの名前と、打ち込むコマンド */
  .control :global(kbd) {
    padding: 2px var(--space-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-s);
    background: var(--raised);
    font: inherit;
    font-size: var(--text-m);
  }

  b {
    font-weight: 600;
  }

  span {
    display: inline-grid;
    color: var(--warn);
    vertical-align: -2px;
  }

  p {
    margin: 2px 0 0;
    color: var(--muted);
    font-size: var(--text-m);
    line-height: 1.5;
  }
</style>
