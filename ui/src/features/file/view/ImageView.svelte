<script lang="ts">
  import { getFiles, getTranslate, getWorkspace } from '../../../app/context.ts';
  import { toMessage } from '../../../app/to-message.ts';
  import IconButton from '../../../components/IconButton.svelte';
  import Zoom from '../../../components/Zoom.svelte';
  import { baseName } from '../../../domain/document.ts';
  import type { ViewProps } from './props.ts';

  /** 画像。SVG も <img> で見せる（中のスクリプトは動かず、外も読まない）。 */
  let { task, file, url }: ViewProps = $props();
  const t = getTranslate();
  const { port } = getFiles();
  const workspace = getWorkspace();
  const copy = () => void port.copyImage(task, file.path).catch((e) => (workspace.error = toMessage(e)));
</script>

<Zoom {t} src={url} alt={baseName(file.path)}>
  {#snippet tools()}<IconButton icon="copy" label={t('image-copy')} onclick={copy} />{/snippet}
</Zoom>
