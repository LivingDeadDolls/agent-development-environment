<script lang="ts">
  import { onMount } from 'svelte';
  import { getTranslate } from '../../../app/context.ts';
  import IconButton from '../../../components/IconButton.svelte';
  import SearchField from '../../../components/SearchField.svelte';

  /** 差分の中の検索。found は、見つかった数と、今いる所（1 から）。 */
  interface Props {
    text: string;
    found: { count: number; index: number };
    onStep: (by: 1 | -1) => void;
    onClose: () => void;
  }
  let { text = $bindable(), found, onStep, onClose }: Props = $props();
  const t = getTranslate();
  let bar: HTMLDivElement;

  /** 開いているときにもう一度 ⌘F を押したら、打ち直せるように全部を選ぶ */
  export function focus() {
    const input = bar.querySelector('input');
    input?.focus();
    input?.select();
  }
  onMount(focus);

  function onkeydown(event: KeyboardEvent) {
    // 日本語の変換を確定する Enter や、やめる Escape では動かさない（NoteEditor と同じ）
    if (event.isComposing || event.keyCode === 229 || event.metaKey) return;
    if (event.key === 'Escape') onClose();
    else if (event.key === 'Enter') onStep(event.shiftKey ? -1 : 1);
    else return;
    event.preventDefault();
    event.stopPropagation();
  }
</script>

<div bind:this={bar} role="search">
  <SearchField label={t('diff-find')} bind:value={text} {onkeydown} />
  <span role="status">{!text ? '' : found.count ? t('find-count', found) : t('find-none')}</span>
  <IconButton icon="arrow-up" label={t('diff-find-previous')} disabled={!found.count} onclick={() => onStep(-1)} />
  <IconButton icon="arrow-down" label={t('diff-find-next')} disabled={!found.count} onclick={() => onStep(1)} />
  <IconButton icon="close" label={t('dialog-close')} onclick={onClose} />
</div>

<style>
  div {
    display: flex;
    flex: none;
    gap: var(--space-1);
    align-items: center;
    padding: var(--space-1) var(--space-2);
    border-block-end: 1px solid var(--line);
  }

  span {
    flex: none;
    color: var(--muted);
    font-size: var(--text-s);
    white-space: nowrap;
  }
</style>
