<script lang="ts">
  import { getFiles, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import PictureDialog, { type Shown } from '../../components/PictureDialog.svelte';
  import { pngOf } from '../../components/png.ts';
  import type { RoomState } from './room.svelte.ts';

  /** 会話の上に重ねて見せるもの。 */
  let { room }: { room: RoomState } = $props();
  const t = getTranslate();
  const { port } = getFiles();
  const workspace = getWorkspace();

  async function copy({ src, path }: Shown) {
    try {
      if (path) await port.copyImage(room.task, path);
      else await port.copyPicture(await pngOf(src));
    } catch (e) {
      workspace.error = toMessage(e);
    }
  }
</script>

{#if room.pictures}<PictureDialog {t} {...room.pictures} onCopy={copy} onClose={() => (room.pictures = null)} />{/if}
