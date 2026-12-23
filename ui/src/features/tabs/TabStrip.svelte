<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import type { Tabs } from '../../app/tabs.svelte.ts';
  import ContextMenu from '../../components/ContextMenu.svelte';
  import Icon from '../../components/Icon.svelte';
  import type { MenuItem } from '../../components/MenuList.svelte';
  import { Reorder } from '../../components/reorder.svelte.ts';
  import { sideAt, type Pane, type Side, type Tab } from '../../domain/layout.ts';
  import type { TabKind } from './kind.ts';

  /** タブの並び。ドラッグで並べ替え、ほかの区画や、区画の端へも動かす。 */
  let { pane, kinds, tabs }: { pane: Pane; kinds: Record<string, TabKind>; tabs: Tabs } = $props();
  const t = getTranslate();
  const title = (tab: Tab) => kinds[tab.kind].title(tab.number);

  let strip: HTMLDivElement;
  const reorder = new Reorder(
    'x',
    () => pane.tabs.map((tab) => tab.id),
    () => strip.querySelectorAll('.tab'),
    (tab, index) => void tabs.move(tab, index),
    { over, drop: (tab) => tabs.dropAt && void tabs.moveTo(tab, tabs.dropAt.pane, tabs.dropAt.side), leave: () => (tabs.dropAt = null) },
  );

  /** 区画の中身の上なら、真ん中か端かで落とす所を決める。タブ列の上なら、自分の列は並べ替え、ほかの列はそこへ入れる。 */
  function over({ clientX, clientY }: PointerEvent): boolean {
    const under = document.elementFromPoint(clientX, clientY);
    const target = under?.closest<HTMLElement>('[data-pane]');
    const id = Number(target?.dataset.pane);
    const row = !!under?.closest('.title-row');
    if (id === pane.id && row) {
      tabs.dropAt = null;
      return false;
    }
    const { left, top, width, height } = (target ?? strip).getBoundingClientRect();
    const side = row ? null : sideAt((clientX - left) / width, (clientY - top) / height);
    // 動かないのと同じになる所には、印を出さない
    tabs.dropAt = target && !(id === pane.id && (side === null || pane.tabs.length === 1)) ? { pane: id, side } : null;
    return true;
  }

  const sides = (act: (side: Side) => void): MenuItem[] => [
    { label: t('side-right'), icon: 'arrow-right', onclick: () => act('right') },
    { label: t('side-left'), icon: 'arrow-left', onclick: () => act('left') },
    { label: t('side-down'), icon: 'arrow-down', onclick: () => act('down') },
    { label: t('side-up'), icon: 'arrow-up', onclick: () => act('up') },
  ];
  /** 「タブを分割」は、そのタブを新しい区画へ移す（1 つしか無いなら、移しても変わらない）。「ターミナルを分割」は、新しいターミナルを隣に開く */
  const menu = (tab: Tab): MenuItem[] => [
    { label: t('tab-split'), icon: 'split-right', disabled: pane.tabs.length === 1, submenu: sides((side) => tabs.moveTo(tab.id, pane.id, side)) },
    { label: t('tab-split-terminal'), icon: 'terminal', submenu: sides((side) => tabs.split(pane.id, side)) },
  ];

  const reveal = (el: HTMLElement) => el.scrollIntoView({ block: 'nearest', inline: 'nearest' });
</script>

<!-- 押しても、ターミナルからキーボードを奪わない -->
<div class="strip" role="tablist" tabindex="-1" bind:this={strip} onmousedown={(event) => event.preventDefault()}>
  {#each pane.tabs as tab (tab.id)}
    <ContextMenu label={t('tab-menu', { tab: title(tab) })} items={menu(tab)}>
      <!-- 閉じるボタンはタブの外に置く。中に置くと、WebKit の読み上げの操作でタブを押したときに、閉じるほうが押される -->
      <div
        class={['tab', { active: tab.id === pane.active }, reorder.classes(tab.id)]}
        role="presentation"
        {@attach tab.id === pane.active && reveal}
        onpointerdown={(event) => reorder.press(event, tab.id)}
        onclickcapture={reorder.swallow}
      >
        <button type="button" role="tab" aria-selected={tab.id === pane.active} onclick={() => tabs.select(tab.id)}>
          <Icon name={kinds[tab.kind].icon} size={13} />{title(tab)}
        </button>
        <button type="button" class="close" aria-label={t('tab-close', { tab: title(tab) })} data-tooltip={t('tab-close', { tab: title(tab) })} onpointerdown={(event) => event.stopPropagation()} onclick={() => tabs.close(tab)}>
          <Icon name="close" size={12} />
        </button>
      </div>
    </ContextMenu>
  {/each}
</div>

<style>
  .strip {
    display: flex;
    flex: 0 1 auto;
    gap: var(--space-1);
    align-items: center;
    align-self: stretch;
    min-width: 0;
    margin-inline-end: var(--space-1);
    padding-inline: var(--space-1);
    overflow-x: auto;
    scrollbar-width: none;
  }

  .tab {
    position: relative;
    display: flex;
    flex: none;
    align-items: center;
    /* 右の「+」（IconButton）と同じ高さと角丸 */
    height: 24px;
    padding-inline-end: var(--space-1);
    border-radius: var(--radius-s);
    color: var(--muted);
    font-size: var(--text-s);
    white-space: nowrap;
  }

  .tab:hover {
    background: color-mix(in srgb, var(--raised) 40%, transparent);
    color: var(--fg);
  }

  .active,
  .active:hover {
    background: var(--raised);
    color: var(--fg);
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
    inset-inline-start: -3px;
  }

  .after::after {
    inset-inline-end: -3px;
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
