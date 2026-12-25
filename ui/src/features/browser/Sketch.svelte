<script lang="ts">
  import { onMount } from 'svelte';
  import { getPages, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import type { IconName } from '../../components/icons.ts';
  import SketchPad, { type SketchTool } from '../../components/SketchPad.svelte';
  import type { Mark } from '../../domain/sketch.ts';

  /** 撮った画像に書き込む画面。ページの上に重ねる。 */
  let { url, onDone, onClose }: { url: string; onDone: (png: Blob) => void; onClose: () => void } = $props();
  const t = getTranslate();
  const pages = getPages();
  const tools: { tool: SketchTool; icon: IconName; label: string }[] = $derived([
    { tool: 'pen', icon: 'pencil', label: t('page-sketch-pen') },
    { tool: 'arrow', icon: 'arrow-up-right', label: t('page-sketch-arrow') },
    { tool: 'box', icon: 'square', label: t('page-sketch-box') },
    { tool: 'text', icon: 'letter', label: t('page-sketch-text') },
    { tool: 'eraser', icon: 'eraser', label: t('page-sketch-eraser') },
  ]);

  let board: HTMLDivElement;
  let pad: SketchPad;
  let tool = $state<SketchTool>('arrow');
  let marks = $state.raw<Mark[]>([]);
  /** 変える前のもの。取り消すと戻す */
  let past = $state.raw<Mark[][]>([]);

  function change(next: Mark[]) {
    past = [...past, marks];
    marks = next;
  }
  function undo() {
    marks = past.at(-1) ?? marks;
    past = past.slice(0, -1);
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') onClose();
    else if (event.key === 'z' && event.metaKey) undo();
    else return;
    event.preventDefault();
    event.stopPropagation();
  }

  onMount(() => {
    pages.port.focus(null);
    board.focus();
  });
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div class="board" role="application" aria-label={t('page-sketch')} tabindex="0" bind:this={board} {@attach pages.over} {onkeydown}>
  <div class="tools" role="toolbar" aria-label={t('page-sketch')}>
    {#each tools as one (one.tool)}
      <IconButton icon={one.icon} label={one.label} aria-pressed={tool === one.tool} onclick={() => (tool = one.tool)} />
    {/each}
    <IconButton icon="undo" label={t('menu-undo')} disabled={!past.length} onclick={undo} />
    <span></span>
    <Button label={t('dialog-cancel')} size="small" onclick={onClose} />
    <Button label={t('page-sketch-done')} size="small" primary onclick={async () => onDone(await pad.finish())} />
  </div>
  <div class="paper"><SketchPad bind:this={pad} {url} alt={t('page-shot-taken')} label={t('page-sketch-text')} {tool} {marks} onChange={change} /></div>
</div>

<style>
  .board {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    outline: none;
    background: var(--bg);
  }

  .tools {
    display: flex;
    flex: none;
    gap: var(--space-1);
    align-items: center;
    padding: var(--space-1) var(--space-2);
    border-block-end: 1px solid var(--line);
  }

  .tools :global([aria-pressed='true']) {
    background: var(--raised);
    color: var(--accent);
  }

  span {
    flex: 1;
  }

  .paper {
    display: flex;
    flex: 1;
    min-height: 0;
    margin: var(--space-3);
    container-type: size;
  }
</style>
