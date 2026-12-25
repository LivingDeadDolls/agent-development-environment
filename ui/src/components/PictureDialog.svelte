<script lang="ts" module>
  export interface Shown {
    src: string;
    name: string;
    /** 元のファイル（作業フォルダから見たパス）。ファイルでなければ空 */
    path: string;
  }
</script>

<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import type { Translate } from '../domain/translate.ts';
  import CopyButton from './CopyButton.svelte';
  import IconButton from './IconButton.svelte';
  import Zoom from './Zoom.svelte';

  /** 画像を大きく見る。いくつかあれば、← と → で前後に移る。置くと開き、閉じると onClose が呼ばれる。 */
  let { t, all, at = 0, onCopy, onClose }: { t: Translate; all: Shown[]; at?: number; onCopy: (one: Shown) => void; onClose: () => void } = $props();
  let dialog: HTMLDialogElement;
  let index = $state(untrack(() => at));
  const now = $derived(all[index]!);
  onMount(() => dialog.showModal());

  const step = (by: number) => (index = (index + by + all.length) % all.length);
  function onkeydown(event: KeyboardEvent) {
    const by = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
    if (!by || event.metaKey) return;
    event.preventDefault();
    step(by);
  }
</script>

<!-- mousedown を止めるのは、閉じて元の所に戻ったキーボードが、続きの mousedown で外れるため（Dialog.svelte と同じ） -->
<dialog
  bind:this={dialog}
  aria-label={now.name || t('picture-label')}
  onclose={onClose}
  {onkeydown}
  onmousedown={(event) => event.target === dialog && event.preventDefault()}
  onpointerdown={(event) => event.target === dialog && dialog.close()}
>
  <div>
    <header>
      <span class="name">{now.name}</span>
      {#if all.length > 1}
        <span>{t('picture-place', { index: index + 1, count: all.length })}</span>
        <IconButton icon="chevron-left" label={t('find-previous')} onclick={() => step(-1)} />
        <IconButton icon="chevron-right" label={t('find-next')} onclick={() => step(1)} />
      {/if}
      <IconButton icon="close" label={t('dialog-close')} onclick={() => dialog.close()} />
    </header>
    {#key now}
      <Zoom {t} src={now.src} alt={now.name}>
        {#snippet tools()}<CopyButton label={t('image-copy')} onclick={() => onCopy(now)} />{/snippet}
      </Zoom>
    {/key}
  </div>
</dialog>

<style>
  dialog {
    box-sizing: border-box;
    width: 94vw;
    max-width: none;
    height: 92vh;
    max-height: none;
    overflow: hidden;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    outline: none;
    background: var(--panel);
    box-shadow: var(--shadow-dialog);
    color: var(--fg);
  }

  dialog::backdrop {
    background: var(--scrim);
  }

  div {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  header {
    display: flex;
    flex: none;
    gap: var(--space-1);
    align-items: center;
    padding: var(--space-1) var(--space-2) var(--space-1) var(--space-3);
    border-block-end: 1px solid var(--line);
    color: var(--muted);
    font-size: var(--text-m);
    font-variant-numeric: tabular-nums;
  }

  .name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
