<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import IconButton from '../../components/IconButton.svelte';

  /** 窓の左端の帯（幅 40px）。上の行には信号機ボタンが重なるので、何も置かず、境界線も引かない。 */
  let { onSettings }: { onSettings: () => void } = $props();
  const t = getTranslate();
</script>

<nav aria-label={t('activity-bar-label')}>
  <div class="title-row" data-tauri-drag-region></div>
  <div class="items" data-tauri-drag-region>
    <!-- 押しても、使っていた所からキーボードを奪わない（閉じたときに、そこへ戻る） -->
    <IconButton icon="gear" size={16} label={t('settings-open')} onmousedown={(event) => event.preventDefault()} onclick={onSettings} />
  </div>
</nav>

<style>
  nav {
    display: flex;
    flex: none;
    flex-direction: column;
    width: 40px;
  }

  .items {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    justify-content: flex-end;
    padding: var(--space-2) 0;
    border-inline-end: 1px solid var(--line);
  }
</style>
