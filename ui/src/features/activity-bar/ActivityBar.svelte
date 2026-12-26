<script lang="ts">
  import { getTranslate, getWorkspace } from '../../app/context.ts';
  import IconButton from '../../components/IconButton.svelte';

  /** 窓の左端の帯（幅 40px）。上の行には信号機ボタンが重なるので、何も置かず、境界線も引かない。 */
  let { onSettings }: { onSettings: () => void } = $props();
  const t = getTranslate();
  const { view } = getWorkspace();
</script>

<nav aria-label={t('activity-bar-label')}>
  <div class="title-row" data-tauri-drag-region></div>
  <div class="items" data-tauri-drag-region>
    <IconButton icon="panel-left" size={16} label={view.now.hidden ? t('sidebar-show') : t('sidebar-hide')} aria-expanded={!view.now.hidden} onclick={() => view.change({ hidden: !view.now.hidden })} />
    <IconButton icon="gear" size={16} label={t('settings-open')} onclick={onSettings} />
  </div>
</nav>

<style>
  nav {
    display: flex;
    flex: none;
    flex-direction: column;
    width: 40px;
    background: var(--bg-veil);
  }

  .items {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    justify-content: space-between;
    padding: var(--space-2) 0;
    border-inline-end: 1px solid var(--line);
  }
</style>
