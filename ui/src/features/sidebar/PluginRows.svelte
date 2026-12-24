<script lang="ts">
  import { getFormat, getPlugins, getTranslate, getWorkspace } from '../../app/context.ts';
  import { everySecond } from '../../app/every-second.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Meter from '../../components/Meter.svelte';
  import type { Plugin, PluginRow } from '../../domain/plugin.ts';

  /** プラグインのスクリプトが出した行。タスクを切り替えたときと、決めた間隔で聞き直す。窓が見えていない間は聞かない。 */
  let { plugin }: { plugin: Plugin } = $props();
  const t = getTranslate();
  const format = getFormat();
  const workspace = getWorkspace();
  const plugins = getPlugins();
  // plugin は、窓に戻るたびに読み直されて別のものになる。中身が変わったときだけ聞き直すように、値にして見る
  const id = $derived(plugin.id);
  const every = $derived(plugin.sidebar!.every);
  // ほかのプラグインの設定（使うアカウントなど）を読むものもある
  const settings = $derived(JSON.stringify(plugins.all.map(({ settings }) => settings.map(({ value }) => value))));

  /** まだ使えないタスクのことは、聞いても答えられない */
  const about = $derived(workspace.making ? null : workspace.task);

  let rows = $state.raw<PluginRow[]>([]);
  /** 出ているのは、切り替える前のもの（返事が遅い） */
  let old = $state(false);
  $effect(() => {
    void settings;
    const [asked, task, wait] = [id, about, every * 1000];
    let current = true;
    let next = 0;
    const late = setTimeout(() => (old = true), 300);
    const stop = everySecond(async () => {
      if (Date.now() < next) return;
      next = Date.now() + wait;
      const found = await plugins.port.rows(asked, task).catch((e): PluginRow[] => {
        const { key, args } = toMessage(e);
        return [{ title: plugin.name, value: t('sidebar-rows-failed'), ratio: null, detail: format(key, args), tone: null }];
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
</script>

{#if rows.length}
  <ul class={{ old }} aria-label={plugin.name}>
    {#each rows as { title, value, ratio, detail, tone }, i (i)}
      <li data-tooltip={detail || undefined}>
        <span class="title">{title}</span><span class={['value', tone]}>{value}</span>
        {#if ratio !== null}<div class="bar"><Meter {ratio} {tone} /></div>{/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  ul {
    display: grid;
    flex: none;
    gap: var(--space-2);
    margin: 0;
    padding: var(--space-3) var(--space-4);
    border-block-start: 1px solid var(--line);
    list-style: none;
  }

  .old {
    opacity: 0.4;
  }

  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--space-1) var(--space-2);
    color: var(--muted);
    font-size: var(--text-s);
  }

  .title,
  .value {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .value {
    color: var(--fg);
    font-variant-numeric: tabular-nums;
  }

  .warning {
    color: var(--warn);
  }

  .error {
    color: var(--err);
  }

  .bar {
    grid-column: 1 / -1;
  }
</style>
