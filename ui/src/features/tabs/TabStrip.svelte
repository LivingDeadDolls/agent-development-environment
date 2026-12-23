<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import type { Tabs } from '../../app/tabs.svelte.ts';
  import Icon from '../../components/Icon.svelte';
  import { Reorder } from '../../components/reorder.svelte.ts';
  import type { Pane, Tab } from '../../domain/layout.ts';
  import type { TabKind } from './kind.ts';

  /** タブの並び。ドラッグで並べ替える。 */
  let { pane, kinds, tabs }: { pane: Pane; kinds: Record<string, TabKind>; tabs: Tabs } = $props();
  const t = getTranslate();
  const title = (tab: Tab) => kinds[tab.kind].title(tab.number);

  let strip: HTMLDivElement;
  const reorder = new Reorder(
    'x',
    () => pane.tabs.map((tab) => tab.id),
    () => strip.children,
    (tab, index) => void tabs.move(tab, index),
  );

  const reveal = (el: HTMLElement) => el.scrollIntoView({ block: 'nearest', inline: 'nearest' });
</script>

<!-- 押しても、ターミナルからキーボードを奪わない -->
<div class="strip" role="tablist" tabindex="-1" bind:this={strip} onmousedown={(event) => event.preventDefault()}>
  {#each pane.tabs as tab (tab.id)}
    <!-- 閉じるボタンはタブの外に置く。中に置くと、WebKit の読み上げの操作でタブを押したときに、閉じるほうが押される -->
    <div
      class={['tab', { active: tab.id === pane.active }, reorder.classes(tab.id)]}
      role="presentation"
      {@attach tab.id === pane.active && reveal}
      onpointerdown={(event) => reorder.press(event, tab.id)}
      onpointermove={reorder.move}
      onpointerup={reorder.release}
      onpointercancel={reorder.cancel}
      onclickcapture={reorder.swallow}
    >
      <button type="button" role="tab" aria-selected={tab.id === pane.active} onclick={() => tabs.select(tab.id)}>
        <Icon name={kinds[tab.kind].icon} size={13} />{title(tab)}
      </button>
      <button type="button" class="close" aria-label={t('tab-close', { tab: title(tab) })} data-tooltip={t('tab-close', { tab: title(tab) })} onpointerdown={(event) => event.stopPropagation()} onclick={() => tabs.close(tab)}>
        <Icon name="close" size={12} />
      </button>
    </div>
  {/each}
</div>

<style>
  .strip {
    display: flex;
    flex: 0 1 auto;
    align-self: stretch;
    min-width: 0;
    /* 右の「+」との間 */
    margin-inline-end: var(--space-2);
    overflow-x: auto;
    scrollbar-width: none;
  }

  .tab {
    position: relative;
    display: flex;
    flex: none;
    align-items: center;
    padding-inline-end: var(--space-1);
    border-inline-end: 1px solid var(--line);
    color: var(--muted);
    font-size: var(--text-s);
    white-space: nowrap;
  }

  .tab:hover,
  .active {
    color: var(--fg);
  }

  .active {
    background: var(--raised);
  }

  .dragged {
    opacity: 0.4;
  }

  /* ドラッグしたタブが入る場所 */
  .before::before,
  .after::after {
    position: absolute;
    inset-block: 0;
    width: 2px;
    background: var(--accent);
    content: '';
  }

  .before::before {
    inset-inline-start: 0;
  }

  .after::after {
    inset-inline-end: 0;
  }

  [role='tab'] {
    display: flex;
    gap: var(--space-1);
    align-items: center;
    align-self: stretch;
    padding-inline: var(--space-2) var(--space-1);
  }

  .close {
    display: grid;
    place-items: center;
    width: 16px;
    height: 16px;
    border-radius: var(--radius-s);
    color: var(--muted);
    opacity: 0.6;
  }

  .close:hover {
    background: var(--line);
    color: var(--fg);
    opacity: 1;
  }
</style>
