<script lang="ts">
  import DiagramText from './DiagramText.svelte';
  import { liveText } from './live-text.svelte.ts';
  import type { ViewProps } from './props.ts';

  /** Mermaid のファイル（.mmd）。横に並べて書くと、打つ手が止まるたびに描き直す。 */
  let { file }: ViewProps = $props();
  const live = liveText(() => file);
</script>

<div><DiagramText text={live.text} /></div>

<style>
  div {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
</style>
