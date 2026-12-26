<script lang="ts">
  import { getFiles, getSettings, getTranslate } from '../../app/context.ts';
  import IconButton from '../../components/IconButton.svelte';
  import Menu from '../../components/Menu.svelte';
  import { baseName, folderOf } from '../../domain/document.ts';

  /** 一覧の上の帯。どのフォルダかと、よく使う操作。 */
  let { task, onCreate, onCollapse }: { task: number; onCreate: (folder: boolean) => void; onCollapse: () => void } = $props();
  const t = getTranslate();
  const files = getFiles();
  const settings = getSettings();
  const { hidden, ignored } = $derived(settings.config.files);
</script>

<div>
  <!-- 読めなければ、一覧のほうに理由が出る -->
  {#await files.port.place(task) then place}
    <!-- 足りなければ途中を縮め、フォルダの名前は残す -->
    <span data-tooltip={place}>{#if folderOf(place)}<i>{folderOf(place)}</i>/{/if}<b>{baseName(place)}</b></span>
  {:catch}
    <span></span>
  {/await}
  <IconButton icon="file-plus" label={t('file-new')} onclick={() => onCreate(false)} />
  <IconButton icon="folder-plus" label={t('folder-new')} onclick={() => onCreate(true)} />
  <Menu
    label={t('file-tools')}
    items={[
      { label: t('file-show-hidden'), selected: hidden, onclick: () => void settings.set('files', { hidden: !hidden }) },
      { label: t('file-show-ignored'), selected: ignored, onclick: () => void settings.set('files', { ignored: !ignored }) },
      { label: t('file-collapse'), lined: true, onclick: onCollapse },
    ]}
  />
</div>

<style>
  div {
    display: flex;
    gap: 2px;
    align-items: center;
    padding: var(--space-1) var(--space-1) var(--space-1) var(--space-3);
  }

  span {
    display: flex;
    flex: 1;
    min-width: 0;
    color: var(--muted);
    font-size: var(--text-s);
    white-space: nowrap;
  }

  i,
  b {
    overflow: hidden;
    font: inherit;
    text-overflow: ellipsis;
  }

  b {
    flex: none;
    max-width: 85%;
    color: var(--fg);
  }
</style>
