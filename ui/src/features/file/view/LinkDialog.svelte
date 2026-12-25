<script lang="ts">
  import { getFiles, getTranslate, getWorkspace } from '../../../app/context.ts';
  import { toMessage } from '../../../app/to-message.ts';
  import Dialog from '../../../components/Dialog.svelte';

  /** 見ているページや PDF の中の、外へのリンクを開く前に、行き先を見せて確かめる。 */
  let { url, onClose }: { url: string; onClose: () => void } = $props();
  const t = getTranslate();
  const { port } = getFiles();
  const workspace = getWorkspace();
  const open = async () => {
    await port.openLink(url).catch((e) => (workspace.error = toMessage(e)));
    return null;
  };
</script>

<Dialog title={t('link-open-title')} submit={t('link-open')} cancel={t('dialog-cancel')} run={open} {onClose}><p>{url}</p></Dialog>

<style>
  p {
    margin: 0;
    font-size: var(--text-m);
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
