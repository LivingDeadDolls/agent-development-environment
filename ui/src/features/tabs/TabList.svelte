<script lang="ts">
  import { getPlugins, getTranslate } from '../../app/context.ts';
  import { statusLabel } from '../../app/status-label.ts';
  import type { Tabs } from '../../app/tabs.svelte.ts';
  import { single } from '../../components/clicks.ts';
  import MenuList, { type MenuItem } from '../../components/MenuList.svelte';
  import { panesOf, type Pane } from '../../domain/layout.ts';
  import type { TabKind } from './kind.ts';

  /** タブが入りきらないときに出す、開いているタブの数。押すと、タブの一覧を出す。 */
  let { kinds, tabs }: { kinds: Record<string, TabKind>; tabs: Tabs } = $props();
  const t = getTranslate();
  const plugins = getPlugins();
  const id = $props.id();
  const close = single((pane: Pane) => void tabs.closePane(pane));
  const items = $derived.by(() => {
    const { groups, active } = tabs.layout ?? { groups: [], active: null };
    return groups.flatMap((group, g): MenuItem[] =>
      panesOf(group).map((pane, p) => {
        const label = tabs.label(pane);
        const title = kinds[pane.kind].title(label);
        const image = plugins.iconOf(label.command);
        const status = tabs.status(pane);
        return {
          label: title,
          badge: tabs.badge(pane),
          icon: status ? { status, label: statusLabel(t, status) } : image ? { image } : kinds[pane.kind].icon,
          selected: group.id === active && pane.id === group.focused,
          // 分割したグループの前後
          lined: g > 0 && p === 0 && ('split' in group.root || 'split' in groups[g - 1].root),
          onclick: () => void tabs.pick(pane.id),
          close: { label: t('tab-close', { tab: title }), onclick: (event) => close(event, pane) },
        };
      }),
    );
  });
  const label = $derived(t('tab-list', { count: items.length }));
</script>

<!-- 押しても、ターミナルからキーボードを奪わない（閉じたときに、そこへ戻す） -->
<button type="button" aria-label={label} data-tooltip={label} popovertarget={id} aria-haspopup="menu" onmousedown={(event) => event.preventDefault()}><span>{items.length}</span></button>
<MenuList {id} {label} {items} />

<style>
  /* 高さは「+」（IconButton）と同じ。幅は、桁が増えても四角の周りが詰まらないように、余白で決める */
  button {
    display: grid;
    flex: none;
    place-items: center;
    height: 24px;
    padding-inline: var(--space-1);
    border-radius: var(--radius-s);
    color: var(--muted);
  }

  button:hover {
    background: var(--raised);
    color: var(--fg);
  }

  span {
    display: grid;
    place-items: center;
    box-sizing: border-box;
    min-width: 16px;
    height: 16px;
    padding-inline: 2px;
    border: 1.5px solid currentcolor;
    border-radius: var(--radius-s);
    font-size: var(--text-xs);
    font-variant-numeric: tabular-nums;
    font-weight: 600;
    line-height: 1;
  }
</style>
