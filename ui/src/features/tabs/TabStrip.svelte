<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import type { Tabs } from '../../app/tabs.svelte.ts';
  import Icon from '../../components/Icon.svelte';
  import type { Pane, Tab } from '../../domain/layout.ts';
  import type { TabKind } from './kind.ts';

  /** タブの並び。ドラッグで並べ替える。 */
  let { pane, kinds, tabs }: { pane: Pane; kinds: Record<string, TabKind>; tabs: Tabs } = $props();
  const t = getTranslate();
  const title = (tab: Tab) => kinds[tab.kind].title(tab.number);

  /** これだけ動いたら、押したのではなくドラッグ */
  const DRAG = 4;
  let strip: HTMLDivElement;
  let pressed: { tab: number; x: number } | null = null;
  /** ドラッグしているタブと、放したときの場所（自分を除いた並びでの番号） */
  let dragging = $state.raw<{ tab: number; index: number } | null>(null);
  const others = $derived(pane.tabs.filter((tab) => tab.id !== dragging?.tab));
  /** 入る場所の印。その右に入るタブと、いちばん右に入るときの最後のタブ */
  const before = $derived(dragging && others[dragging.index]?.id);
  const after = $derived(dragging && dragging.index >= others.length ? others.at(-1)?.id : null);

  function onpointermove(event: PointerEvent) {
    // タブの外で放すと、放したことが届かない
    if (!(event.buttons & 1)) return cancel();
    if (!pressed || (!dragging && Math.abs(event.clientX - pressed.x) < DRAG)) return;
    const { tab } = pressed;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    const middles = [...strip.children].filter((_, i) => pane.tabs[i]?.id !== tab).map((el) => el.getBoundingClientRect()).map((r) => r.left + r.width / 2);
    dragging = { tab, index: middles.filter((x) => x < event.clientX).length };
  }

  function onpointerup() {
    if (dragging) void tabs.move(dragging.tab, dragging.index);
    cancel();
  }

  function cancel() {
    pressed = null;
    dragging = null;
  }

  const reveal = (el: HTMLElement) => el.scrollIntoView({ block: 'nearest', inline: 'nearest' });
</script>

<!-- 押しても、ターミナルからキーボードを奪わない -->
<div class="strip" role="tablist" tabindex="-1" bind:this={strip} onmousedown={(event) => event.preventDefault()}>
  {#each pane.tabs as tab (tab.id)}
    <!-- 閉じるボタンはタブの外に置く。中に置くと、WebKit の読み上げの操作でタブを押したときに、閉じるほうが押される -->
    <div
      class={['tab', { active: tab.id === pane.active, dragged: dragging?.tab === tab.id, before: before === tab.id, after: after === tab.id }]}
      role="presentation"
      {@attach tab.id === pane.active && reveal}
      onpointerdown={(event) => event.button === 0 && (pressed = { tab: tab.id, x: event.clientX })}
      {onpointermove}
      {onpointerup}
      onpointercancel={cancel}
    >
      <button type="button" role="tab" aria-selected={tab.id === pane.active} title={title(tab)} onclick={() => tabs.select(tab.id)}>
        <Icon name={kinds[tab.kind].icon} size={13} />{title(tab)}
      </button>
      <button type="button" class="close" aria-label={t('tab-close', { tab: title(tab) })} title={t('tab-close', { tab: title(tab) })} onpointerdown={(event) => event.stopPropagation()} onclick={() => tabs.close(tab)}>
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
