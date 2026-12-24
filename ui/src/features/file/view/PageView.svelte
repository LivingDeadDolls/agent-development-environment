<script lang="ts">
  import { baseName } from '../../../domain/document.ts';
  import Frame from './Frame.svelte';
  import type { ViewProps } from './props.ts';

  /** HTML のページ。同じ作業フォルダの画像・CSS・スクリプトは読めるが、中身を取り出すことはできない（apps/desktop/src/work.rs）。保存すると、読み直す。 */
  let { file, url, focused }: ViewProps = $props();
</script>

<Frame src={url} title={baseName(file.path)} {focused} scripts />
