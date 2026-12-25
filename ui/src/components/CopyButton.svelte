<script lang="ts">
  import { onDestroy } from 'svelte';
  import IconButton from './IconButton.svelte';

  /** クリップボードに写すボタン。写したことが分かるように、少しの間、印が変わる。 */
  let { label, size = 13, onclick }: { label: string; size?: number; onclick: () => void } = $props();
  /** 印を変えておく時間（ミリ秒） */
  const SHOWN = 1500;
  let done = $state(false);
  let timer = 0;
  onDestroy(() => clearTimeout(timer));

  function copy() {
    onclick();
    done = true;
    clearTimeout(timer);
    timer = window.setTimeout(() => (done = false), SHOWN);
  }
</script>

<IconButton icon={done ? 'check' : 'copy'} {label} {size} onclick={copy} />
