<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import Icon from '../../components/Icon.svelte';
  import type { Plugin } from '../../domain/plugin.ts';

  /** プラグインのアイコン・名前・バージョン・作者・説明。large は、詳細の画面の先頭に出すとき。 */
  let { plugin, large = false }: { plugin: Plugin; large?: boolean } = $props();
  const t = getTranslate();
  const { icon, name, version, author, detail, builtin, parent, problem } = $derived(plugin);
  const about = $derived([version && t('settings-plugin-version', { version }), author ? t('settings-plugin-author', { author }) : builtin && !parent && t('settings-section-plugins-builtin')].filter(Boolean));
</script>

<span class={['summary', { large }]}>
  <span class="art">{#if icon}<img src={icon} alt="" draggable="false" />{:else}<Icon name="plug" size={large ? 26 : 18} />{/if}</span>
  <span class="text">
    <b>{name}</b>
    {#each about as one (one)}<small>{one}</small>{/each}
    <span class={['detail', { problem }]}>{problem ? t('settings-plugin-problem', { problem }) : detail}</span>
  </span>
</span>

<style>
  .summary {
    display: flex;
    flex: 1;
    gap: var(--space-3);
    align-items: center;
    min-width: 0;
  }

  .art {
    display: grid;
    flex: none;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: var(--radius-l);
    background: var(--raised);
    color: var(--muted);
  }

  img {
    width: 20px;
    height: 20px;
  }

  .large .art {
    width: 52px;
    height: 52px;
  }

  .large img {
    width: 30px;
    height: 30px;
  }

  .text {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  b {
    margin-inline-end: var(--space-2);
    font-weight: 600;
  }

  .large b {
    font-size: var(--text-xl);
  }

  small {
    margin-inline-end: var(--space-2);
    color: var(--muted);
    font-size: var(--text-s);
  }

  .detail {
    display: block;
    margin-block-start: 2px;
    color: var(--muted);
    font-size: var(--text-m);
    line-height: 1.5;
  }

  .detail.problem {
    color: var(--err);
  }
</style>
