<script lang="ts">
  import { getFiles, getTranslate, getWorkspace } from '../../../app/context.ts';
  import { toMessage } from '../../../app/to-message.ts';
  import Button from '../../../components/Button.svelte';

  /** ここでは見せられないファイル。理由と、ほかで開く口。 */
  let { task, path, reason }: { task: number; path: string; reason: string } = $props();
  const t = getTranslate();
  const { port } = getFiles();
  const workspace = getWorkspace();
  const fail = (e: unknown) => void (workspace.error = toMessage(e));
</script>

<div class="none" role="alert">
  <p>{reason}</p>
  <!-- 圧縮ファイルの中のものは、ほかのアプリでは開けない -->
  {#if !path.includes('!/')}
    <div><Button label={t('file-open-outside')} onclick={() => void port.openOutside(task, path).catch(fail)} /><Button label={t('file-reveal')} onclick={() => void port.reveal(task, path).catch(fail)} /></div>
  {/if}
</div>

<style>
  .none {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: var(--space-3);
    align-items: center;
    justify-content: center;
    min-height: 0;
    padding: var(--space-4);
    color: var(--muted);
    font-size: var(--text-m);
    text-align: center;
  }

  .none div {
    display: flex;
    gap: var(--space-2);
    color: var(--fg);
  }

  p {
    margin: 0;
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
