<script lang="ts">
  import { getFormat, getPlugins, getTranslate, getWorkspace } from '../../app/context.ts';
  import { everySecond } from '../../app/every-second.ts';
  import { toMessage } from '../../app/to-message.ts';
  import MenuList from '../../components/MenuList.svelte';
  import Meter from '../../components/Meter.svelte';
  import type { Plugin, PluginRow, PluginRowItem } from '../../domain/plugin.ts';

  /** プラグインのスクリプトが出した行。タスクを切り替えたときと、決めた間隔と、行を押した後に聞き直す。窓が見えていない間と、サイドバーを隠している間は聞かない。 */
  let { plugin }: { plugin: Plugin } = $props();
  const menu = $props.id();
  const t = getTranslate();
  const format = getFormat();
  const workspace = getWorkspace();
  const plugins = getPlugins();
  // plugin は、窓に戻るたびに読み直されて別のものになる。中身が変わったときだけ聞き直すように、値にして見る
  const id = $derived(plugin.id);
  const every = $derived(plugin.sidebar!.every);
  /** 設定の値。ほかのプラグインのもの（使うアカウントなど）を読むものもあるので、全部。開いているプロジェクトだけの値も */
  let settings = $state<string | null>(null);
  $effect(() => {
    void plugins.all;
    const { project } = workspace;
    const keep = (all: Plugin[]) => {
      if (project === workspace.project) settings = JSON.stringify(all.map(({ settings }) => settings.map(({ value, own }) => [value, own])));
    };
    plugins.port.list(project).then(keep, () => {});
  });

  /** まだ使えないタスクのことは、聞いても答えられない */
  const about = $derived(workspace.making ? null : workspace.task);

  let rows = $state.raw<PluginRow[]>([]);
  /** 出ているのは、切り替える前のもの（返事が遅い） */
  let old = $state(false);
  /** 次に聞く時刻 */
  let next = 0;
  $effect(() => {
    if (settings === null) return;
    const [asked, task, wait] = [id, about, every * 1000];
    let current = true;
    next = 0;
    const late = setTimeout(() => (old = true), 300);
    const stop = everySecond(async () => {
      if (Date.now() < next) return;
      next = Date.now() + wait;
      const found = await plugins.port.rows(asked, task).catch((e): PluginRow[] => {
        const { key, args } = toMessage(e);
        return [{ title: plugin.name, value: t('sidebar-rows-failed'), ratio: null, detail: format(key, args), tone: null, mark: null, items: [] }];
      });
      if (!current) return;
      clearTimeout(late);
      [rows, old] = [found, false];
    });
    return () => {
      current = false;
      clearTimeout(late);
      stop();
    };
  });

  async function press({ command, args }: PluginRowItem) {
    try {
      await plugins.port.run(plugin.id, command, about, args);
      next = 0;
    } catch (e) {
      workspace.error = toMessage(e);
    }
  }
</script>

{#snippet body({ title, value, ratio, mark, tone }: PluginRow)}
  <span class="title">{title}</span><span class={['value', tone]}>{value}</span>
  {#if ratio !== null}<span class="bar"><Meter {ratio} {mark} {tone} /></span>{/if}
{/snippet}

{#if rows.length}
  <ul class={{ old }} aria-label={plugin.name}>
    {#each rows as row, i (i)}
      <li>
        {#if row.items.length > 1}
          <button type="button" class="row" data-tooltip={row.detail || undefined} popovertarget="{menu}-{i}" aria-haspopup="menu">{@render body(row)}</button>
          <MenuList id="{menu}-{i}" label={row.title} items={row.items.map((item) => ({ label: item.title, selected: item.selected, onclick: () => void press(item) }))} />
        {:else if row.items.length}
          <button type="button" class="row" data-tooltip={row.detail || undefined} onclick={() => void press(row.items[0])}>{@render body(row)}</button>
        {:else}
          <div class="row" data-tooltip={row.detail || undefined}>{@render body(row)}</div>
        {/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  ul {
    display: grid;
    flex: none;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--space-2);
    margin: 0;
    padding: var(--space-3) var(--space-4);
    border-block-start: 1px solid var(--line);
    list-style: none;
  }

  .old {
    opacity: 0.4;
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-1) var(--space-2);
    box-sizing: border-box;
    width: calc(100% + 2 * var(--space-2));
    margin: calc(-1 * var(--space-1)) calc(-1 * var(--space-2));
    padding: var(--space-1) var(--space-2);
    border-radius: var(--radius-m);
    color: var(--muted);
    font-size: var(--text-s);
    text-align: start;
  }

  button:hover {
    background: var(--raised);
  }

  .title,
  .value {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* サイドバーを狭めたときは、見出しが読めるように、値を次の行に送る */
  .title {
    flex: 1 1 7em;
  }

  .value {
    max-width: 100%;
    margin-inline-start: auto;
    color: var(--fg);
    font-variant-numeric: tabular-nums;
  }

  .done {
    color: var(--done);
  }

  .warning {
    color: var(--warn);
  }

  .error {
    color: var(--err);
  }

  .bar {
    width: 100%;
  }
</style>
