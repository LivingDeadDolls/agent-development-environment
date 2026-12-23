<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import type { Tabs } from '../../app/tabs.svelte.ts';
  import ContextMenu from '../../components/ContextMenu.svelte';
  import Icon from '../../components/Icon.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import type { MenuItem } from '../../components/MenuList.svelte';
  import { Reorder } from '../../components/reorder.svelte.ts';
  import { panesOf, sideAt, type Group } from '../../domain/layout.ts';
  import { titleOf, type TabKind } from './kind.ts';

  /** タブ列。1 つのタブが、1 つのグループ。ドラッグで並べ替え、見えている区画の端へ落とすと、そのグループに加わる。 */
  let { kinds, tabs }: { kinds: Record<string, TabKind>; tabs: Tabs } = $props();
  const t = getTranslate();
  const groups = $derived(tabs.layout?.groups ?? []);
  const divided = (group: Group) => 'split' in group.root;
  /** 1 つずつのタブに出すもの */
  const shown = $derived(
    groups.map((group) => {
      const panes = panesOf(group);
      return { group, title: titleOf(panes, kinds, tabs), icon: kinds[panes[0].kind].icon, active: group.id === tabs.layout?.active };
    }),
  );

  let row: HTMLDivElement;
  const reorder = new Reorder(
    'x',
    () => groups.map((group) => group.id),
    () => row.querySelectorAll('.tab'),
    (group, index) => void tabs.move(group, index),
    { over, drop: (group) => tabs.dropAt && void tabs.merge(group, tabs.dropAt.pane, tabs.dropAt.side), leave: () => (tabs.dropAt = null) },
  );

  /** タブ列の上なら、並べ替え。区画の上なら、端のときだけ、そこへ落とせる。 */
  function over({ clientX, clientY }: PointerEvent, group: number): boolean {
    const under = document.elementFromPoint(clientX, clientY);
    const target = under?.closest<HTMLElement>('[data-pane]');
    tabs.dropAt = null;
    // 見えている区画は、前に出ているグループのもの。自分自身には落とせない
    if (target && group !== tabs.layout?.active) {
      const { left, top, width, height } = target.getBoundingClientRect();
      const side = sideAt((clientX - left) / width, (clientY - top) / height);
      if (side) tabs.dropAt = { pane: Number(target.dataset.pane), side };
    }
    return !row.contains(under);
  }

  /** 対象は、グループで最後に使っていた区画 */
  const menu = (group: Group): MenuItem[] => [
    {
      label: t('tab-split'),
      icon: 'split-right',
      submenu: [
        { label: t('side-right'), icon: 'panel-right', onclick: () => tabs.split(group.id, 'right') },
        { label: t('side-left'), icon: 'panel-left', onclick: () => tabs.split(group.id, 'left') },
        { label: t('side-down'), icon: 'panel-down', onclick: () => tabs.split(group.id, 'down') },
        { label: t('side-up'), icon: 'panel-up', onclick: () => tabs.split(group.id, 'up') },
      ],
    },
    ...(divided(group)
      ? ([
          { label: t('pane-detach'), icon: 'box-out', onclick: () => tabs.detach(group.focused) },
          { label: t('pane-close'), icon: 'close', onclick: () => tabs.closeFocused(group) },
        ] satisfies MenuItem[])
      : []),
  ];

  const reveal = (el: HTMLElement) => el.scrollIntoView({ block: 'nearest', inline: 'nearest' });
</script>

<!-- 空いている所をつかむと、窓が動く -->
<div class="title-row" data-tauri-drag-region bind:this={row}>
  <!-- 押しても、ターミナルからキーボードを奪わない -->
  <div class="strip" role="tablist" tabindex="-1" onmousedown={(event) => event.preventDefault()}>
    {#each shown as { group, title, icon, active } (group.id)}
      <ContextMenu label={t('tab-menu', { tab: title })} items={menu(group)}>
        <!-- 閉じるボタンはタブの外に置く。中に置くと、WebKit の読み上げの操作でタブを押したときに、閉じるほうが押される -->
        <div
          class={['tab', { active }, reorder.classes(group.id)]}
          role="presentation"
          {@attach active && reveal}
          onpointerdown={(event) => reorder.press(event, group.id)}
          onclickcapture={reorder.swallow}
        >
          <button type="button" role="tab" aria-selected={active} onclick={() => tabs.select(group.id)}>
            <Icon name={icon} size={13} /><span class="name" data-tooltip={title}>{title}</span>
          </button>
          <button type="button" class="close" aria-label={t('tab-close', { tab: title })} data-tooltip={t('tab-close', { tab: title })} onpointerdown={(event) => event.stopPropagation()} onclick={() => tabs.closeGroup(group)}>
            <Icon name="close" size={12} />
          </button>
        </div>
      </ContextMenu>
    {/each}
  </div>
  <IconButton icon="plus" label={t('tab-new')} onclick={() => tabs.add()} />
  <div class="gap" data-tauri-drag-region></div>
  {#if tabs.front && divided(tabs.front)}
    <IconButton icon={tabs.zoomed === null ? 'expand' : 'collapse'} label={tabs.zoomed === null ? t('pane-zoom') : t('pane-unzoom')} onclick={() => tabs.zoom()} />
  {/if}
</div>

<style>
  .title-row {
    min-width: 0;
    padding-inline-end: var(--space-1);
    background: var(--bg);
  }

  .gap {
    flex: 1;
    align-self: stretch;
  }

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

  .name {
    overflow: hidden;
    max-width: 200px;
    text-overflow: ellipsis;
    white-space: nowrap;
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
