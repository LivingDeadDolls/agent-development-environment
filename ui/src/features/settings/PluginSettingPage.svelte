<script lang="ts">
  import { getAttempt, getPlugins, getTranslate } from '../../app/context.ts';
  import Badge from '../../components/Badge.svelte';
  import Spinner from '../../components/Spinner.svelte';
  import Button from '../../components/Button.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import { iconNamed } from '../../components/icons.ts';
  import Menu from '../../components/Menu.svelte';
  import Meter from '../../components/Meter.svelte';
  import { Reorder } from '../../components/reorder.svelte.ts';
  import TextField from '../../components/TextField.svelte';
  import type { PageAction, PageRow, Plugin, SettingPage } from '../../domain/plugin.ts';
  import Section from './Section.svelte';

  /** プラグインの設定の子ページ。中身（行と、できること）はプラグインが決め、描くのはここ。 */
  let { plugin, page, act }: { plugin: Plugin; page: SettingPage; act: (what: () => Promise<void>) => Promise<void> } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const plugins = getPlugins();
  const rows = $derived(plugins.rowsOf(plugin.id, page.id));
  const waiting = $derived(plugins.waitingFor(plugin.id, page.id));
  /** 文字を打ってもらっている操作 */
  let asking = $state.raw<{ action: PageAction; row: PageRow } | null>(null);
  let text = $state('');

  let list: HTMLElement;
  const mover = $derived(page.actions.find(({ place }) => place === 'drag'));
  // 行の番号でつかむ
  const reorder = new Reorder(
    'y',
    () => (rows ?? []).map((_, i) => i),
    () => list.querySelectorAll('.movable'),
    (from, index) => {
      const [action, row] = [mover, rows?.[from]];
      if (action && row) void act(() => plugins.moveRow(plugin.id, page.id, action, row, index));
    },
  );
  const press = (event: PointerEvent, i: number) => {
    // ボタンと、開いたメニューの上は、つかむ所ではない
    if (mover && !(event.target as Element).closest('button, [popover]')) reorder.press(event, i);
  };

  const placed = (place: PageAction['place'], row?: PageRow) => page.actions.filter((action) => action.place === place && (!row || row.actions.includes(action.id)));
  function start(action: PageAction, row?: PageRow) {
    if (!action.input || !row) return void act(() => plugins.actOnPage(plugin.id, page.id, action, row?.value));
    text = row.label;
    asking = { action, row };
  }
</script>

<div bind:this={list}>
  <Section title={page.heading || undefined}>
    {#snippet tools()}
      {#each placed('heading') as action (action.id)}
        <IconButton icon={iconNamed(action.icon, 'plus')} size={16} label={action.title} disabled={!!waiting} onclick={() => start(action)} />
      {/each}
    {/snippet}
    {#each rows ?? [] as row, i (row.value)}
      {const more = $derived(placed('more', row))}
      <!-- svelte-ignore a11y_no_static_element_interactions（キーボードでは、CLI の plugin page で並べ替える） -->
      <div class={['row', 'movable', mover && reorder.classes(i)]} onpointerdown={(event) => press(event, i)}>
        <div class="text">
          <div class="line">
            <b>{row.title}</b>
            {#if row.current}<Badge text={t('settings-plugin-page-current')} strong />{/if}
          </div>
          {#if row.label || row.detail}
            <div class="line">
              {#if row.label}<Badge text={row.label} />{/if}
              <span>{row.detail}</span>
            </div>
          {/if}
        </div>
        {#each placed('row', row) as action (action.id)}
          <Button label={action.title} size="small" onclick={() => start(action, row)} />
        {/each}
        {#if more.length}
          <Menu label={t('settings-plugin-page-more', { name: row.title })} items={more.map((action) => ({ label: action.title, onclick: () => start(action, row) }))} />
        {/if}
        {#if row.meters.length}
          <div class="meters" style:--count={row.meters.length}>
            {#each row.meters as { title, ratio, text, tone }, i (i)}
              <div class="meter">
                <span>{title}</span>
                <Meter {ratio} {tone} />
                <span class="amount">{text}</span>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    {/each}
    {#if waiting}
      <div class="row">
        <Spinner />
        <div class="text" role="status"><span>{waiting}</span></div>
        <Button label={t('dialog-cancel')} size="small" onclick={() => void act(() => plugins.port.cancelOnPage(plugin.id, page.id))} />
      </div>
    {/if}
  </Section>
</div>

{#if asking}
  {const { action, row } = $derived(asking)}
  <Dialog
    title={action.title}
    submit={action.title}
    cancel={t('dialog-cancel')}
    run={() => attempt(() => plugins.actOnPage(plugin.id, page.id, action, row.value, text.trim()))}
    onClose={() => (asking = null)}
  >
    <TextField label={action.input ?? ''} bind:value={text} />
  </Dialog>
{/if}

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    align-items: center;
    padding: var(--space-3) var(--space-4);
  }

  .movable {
    position: relative;
  }

  .dragged {
    opacity: 0.4;
  }

  /* ドラッグした行が入る場所 */
  .before::before,
  .after::after {
    position: absolute;
    inset-inline: 0;
    height: 2px;
    background: var(--accent);
    content: '';
  }

  .before::before {
    top: 0;
  }

  .after::after {
    bottom: 0;
  }

  .text {
    flex: 1 0 0;
    min-width: 0;
  }

  .line {
    display: flex;
    gap: 6px;
    align-items: center;
  }

  .line + .line {
    margin-block-start: 2px;
  }

  /* ある枠だけを左から詰めて、行の幅いっぱいに、同じ幅で並べる */
  .meters {
    display: grid;
    flex: 0 0 100%;
    grid-template-columns: repeat(var(--count), minmax(0, 1fr));
    gap: var(--space-4);
  }

  .meter {
    display: grid;
    grid-template-columns: auto 1fr 80px;
    gap: 6px;
    align-items: center;
  }

  .meter .amount {
    font-variant-numeric: tabular-nums;
    text-align: end;
  }

  b,
  span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  b {
    font-weight: 600;
  }

  span {
    color: var(--muted);
    font-size: var(--text-s);
  }
</style>
