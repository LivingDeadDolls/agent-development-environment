<script lang="ts">
  import { onDestroy } from 'svelte';
  import IconButton from './IconButton.svelte';

  /** クリップボードに写すボタン。写せたら、少しの間、チェックと copied の文に変わる。 */
  let { label, copied, size = 14, onclick }: { label: string; copied: string; size?: number; onclick: () => Promise<void> } = $props();
  /** 印を変えておく時間（ミリ秒） */
  const SHOWN = 1500;
  let done = $state(false);
  let timer = 0;
  onDestroy(() => clearTimeout(timer));

  async function copy() {
    await onclick();
    done = true;
    clearTimeout(timer);
    timer = window.setTimeout(() => (done = false), SHOWN);
  }
</script>

<!-- tabindex: 書かないと、WebKit は Tab でボタンに止まらない -->
<IconButton icon={done ? 'check' : 'copy'} label={done ? copied : label} {size} tabindex={0} onclick={() => void copy()} />
