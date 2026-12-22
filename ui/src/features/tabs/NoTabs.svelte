<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import IconButton from '../../components/IconButton.svelte';

  /** タブを全部閉じたときの表示。タブ列と同じ高さの行に「+」を残す。 */
  let { onAdd }: { onAdd: () => void } = $props();
  const t = getTranslate();
</script>

<div class="title-row" data-tauri-drag-region>
  <IconButton icon="plus" label={t('tab-new')} onclick={onAdd} />
</div>
<p>{t('tab-none')}</p>

<style>
  .title-row {
    padding-inline: var(--space-1);
    background: var(--bg);
  }

  p {
    display: grid;
    flex: 1;
    place-items: center;
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
  }
</style>
