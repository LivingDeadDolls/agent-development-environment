<script lang="ts">
  import { baseName } from '../../../domain/document.ts';
  import Frame from './Frame.svelte';
  import type { ViewProps } from './props.ts';

  /** PDF。macOS（WebKit）の表示をそのまま使う。パスワードの付いたものは、中で聞かれる。 */
  let { file, url, focused }: ViewProps = $props();
</script>

<Frame src={url} label={baseName(file.path)} {focused} plain />
