<script lang="ts">
  import { getPlugins } from '../../app/context.ts';
  import Icon from '../../components/Icon.svelte';
  import type { Plugin, PluginHit } from '../../domain/plugin.ts';

  /** 名前の欄に打ったもので、プラグインが見つけたもの（Issue など）。選ぶと、そのプラグインの画面で、タスクを始める。 */
  interface Props {
    query: string;
    /** この中で探す */
    project: number;
    onPick: (plugin: string, hit: PluginHit) => void;
  }
  let { query, project, onPick }: Props = $props();
  const plugins = getPlugins();

  /** 1 つのプラグインから出す数。下の欄を、押しやらないように */
  const MOST = 3;
  /** 打つのが止まってから聞くまで（ミリ秒） */
  const PAUSE = 300;
  let found = $state.raw<{ plugin: Plugin; hits: PluginHit[] }[]>([]);
  $effect(() => {
    const [word, asked, searchers] = [query.trim(), project, plugins.searchers];
    if (!word || !searchers.length) {
      found = [];
      return;
    }
    let live = true;
    const timer = setTimeout(async () => {
      // 見つからないだけなので、失敗は知らせない（タスクは、このまま作れる）
      const ask = async (plugin: Plugin) => ({ plugin, hits: (await plugins.port.search(plugin.id, word, { project: asked, start: true }).catch(() => [])).slice(0, MOST) });
      const all = await Promise.all(searchers.map(ask));
      if (live) found = all.filter(({ hits }) => hits.length);
    }, PAUSE);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  });
</script>

{#each found as { plugin, hits } (plugin.id)}
  <div role="group" aria-label={plugin.name}>
    {#each hits as hit, i (i)}
      <button type="button" tabindex="0" onclick={() => onPick(plugin.id, hit)}>
        {#if plugin.icon}<img src={plugin.icon} alt="" width="14" height="14" draggable="false" />{:else}<Icon name="plug" size={14} />{/if}
        <span class="text">{hit.title}{#if hit.detail}<small>{hit.detail}</small>{/if}</span>
      </button>
    {/each}
  </div>
{/each}

<style>
  div {
    display: grid;
    gap: 2px;
    margin-block-start: calc(-1 * var(--space-2));
  }

  button {
    display: flex;
    gap: var(--space-2);
    align-items: flex-start;
    padding: 5px var(--space-2);
    border-radius: var(--radius-m);
    font-size: var(--text-m);
    text-align: start;
  }

  button:hover {
    background: var(--raised);
  }

  button:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }

  .text {
    display: grid;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  small {
    color: var(--muted);
    font-size: var(--text-s);
  }
</style>
