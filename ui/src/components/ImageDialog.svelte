<script lang="ts">
  import { onMount } from 'svelte';
  import IconButton from './IconButton.svelte';

  /** 画像を大きく見る。置くと開き、閉じると onClose が呼ばれる。画像か外側を押しても、Escape でも閉じる。close は、閉じるボタンの名前。 */
  let { name, url, close, onClose }: { name: string; url: string; close: string; onClose: () => void } = $props();
  let dialog: HTMLDialogElement;
  onMount(() => dialog.showModal());
</script>

<!-- mousedown を止めるのは、閉じて元の所に戻ったキーボードが、続きの mousedown で外れるため（Dialog.svelte と同じ） -->
<dialog bind:this={dialog} aria-label={name} onclose={onClose} onmousedown={(event) => event.preventDefault()} onpointerdown={({ target }) => !(target as Element).closest('button') && dialog.close()}>
  <img src={url} alt={name} draggable="false" />
  <span class="close"><IconButton icon="close" label={close} size={16} onclick={() => dialog.close()} /></span>
</dialog>

<style>
  dialog {
    overflow: visible;
    max-width: none;
    max-height: none;
    padding: 0;
    border: 0;
    background: none;
    color: var(--fg);
  }

  dialog::backdrop {
    background: var(--scrim);
  }

  img {
    display: block;
    max-width: 90vw;
    max-height: 90vh;
    border-radius: var(--radius-l);
    background: var(--panel);
    box-shadow: var(--shadow-dialog);
  }

  .close {
    position: absolute;
    inset: var(--space-2) var(--space-2) auto auto;
    border-radius: var(--radius-s);
    background: var(--panel);
  }
</style>
