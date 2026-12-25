<script lang="ts">
  import { getTranslate } from '../../../app/context.ts';
  import { baseName } from '../../../domain/document.ts';
  import { isSound } from '../../../domain/view.ts';
  import type { ViewProps } from './props.ts';

  /** 動画と音。見る所だけを、少しずつ読む。 */
  let { file, url }: ViewProps = $props();
  const t = getTranslate();
  /** 再生できない形（Mac に、開く仕組みが無い）だった URL */
  let failed = $state('');
</script>

<div>
  {#if failed === url}
    <p>{t('media-failed')}</p>
  {:else if isSound(file.path)}
    <audio src={url} controls aria-label={baseName(file.path)} onerror={() => (failed = url)}></audio>
  {:else}
    <!-- svelte-ignore a11y_media_has_caption -->
    <video src={url} controls playsinline preload="metadata" aria-label={baseName(file.path)} onerror={() => (failed = url)}></video>
  {/if}
</div>

<style>
  div {
    display: grid;
    flex: 1;
    place-items: center;
    min-height: 0;
    background: var(--bg);
  }

  video {
    max-width: 100%;
    max-height: 100%;
    min-height: 0;
  }

  p {
    color: var(--muted);
    font-size: var(--text-m);
  }
</style>
