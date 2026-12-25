<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import { fileData } from '../../domain/document.ts';
  import FileContent from './FileContent.svelte';

  /** ファイルのペイン。仮のタブでは、見せるファイルが入れ替わる。 */
  let { task, data, focused, onData }: { task: number; data: unknown; focused: boolean; onData: (data: unknown) => Promise<void> } = $props();
  const t = getTranslate();
  const at = $derived(fileData(data));
</script>

{#if at}
  {#key at.path}<FileContent {task} {at} {focused} {onData} />{/key}
{:else}
  <p>{t('file-none')}</p>
{/if}

<style>
  p {
    display: grid;
    flex: 1;
    place-items: center;
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
  }
</style>
