<script module lang="ts">
  /** 最後に選んだ探し方。閉じても、ほかのタブでも同じ */
  const chosen = $state<FindOptions>({ caseSensitive: false, regex: false });
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { getTranslate } from '../../app/context.ts';
  import IconButton from '../../components/IconButton.svelte';
  import SearchField from '../../components/SearchField.svelte';
  import type { FindOptions } from './screen.ts';

  /** ターミナルの出力の検索。新しい出力（下）から、古いほう（上）へ探していく。 */
  interface Props {
    /** 見つかった数と、今いる所（1 から。多すぎて数えないときは 0） */
    found: { count: number; index: number };
    onFind: (text: string, direction: 'older' | 'newer', options: FindOptions) => void;
    onClose: () => void;
  }
  let { found, onFind, onClose }: Props = $props();
  const t = getTranslate();
  let text = $state('');
  /** 書きかけの正規表現（閉じていないかっこなど） */
  const invalid = $derived.by(() => {
    try {
      return chosen.regex && !new RegExp(text);
    } catch {
      return true;
    }
  });
  const any = $derived(!!text && !invalid && found.count > 0);
  let bar: HTMLDivElement;

  /** 開いているときにもう一度 ⌘F を押したら、打ち直せるように全部を選ぶ */
  export function focus() {
    const input = bar.querySelector('input');
    input?.focus();
    input?.select();
  }
  onMount(focus);

  const find = (direction: 'older' | 'newer') => onFind(invalid ? '' : text, direction, { ...chosen });

  /** ボタンで前後に移る。キーボードは欄に戻す（WebKit は、押したボタンにフォーカスを入れず、欄から外すだけ） */
  function step(direction: 'older' | 'newer') {
    find(direction);
    bar.querySelector('input')?.focus();
  }

  function toggle(option: keyof FindOptions) {
    chosen[option] = !chosen[option];
    step('older');
  }

  function onkeydown(event: KeyboardEvent) {
    // 日本語の変換を確定する Enter や、やめる Escape では動かさない（WebKit では、isComposing が先に false になり、keyCode の 229 だけが残る）。
    // ⌘ を押しながらのキーは、メニューのもの
    if (event.isComposing || event.keyCode === 229 || event.metaKey) return;
    if (event.key === 'Escape') onClose();
    else if (event.key === 'Enter') find(event.shiftKey ? 'newer' : 'older');
    else return;
    event.preventDefault();
  }
</script>

<div bind:this={bar} role="search">
  <SearchField label={t('find-label')} bind:value={text} oninput={() => find('older')} {onkeydown} />
  <span role="status">
    {#if !text}{:else if invalid}{t('find-invalid')}{:else if !found.count}{t('find-none')}{:else if found.index}{t('find-count', found)}{:else}{t('find-many', { count: found.count })}{/if}
  </span>
  <IconButton icon="letter-case" label={t('find-case')} aria-pressed={chosen.caseSensitive} onclick={() => toggle('caseSensitive')} />
  <IconButton icon="regex" label={t('find-regex')} aria-pressed={chosen.regex} onclick={() => toggle('regex')} />
  <IconButton icon="arrow-up" label={t('find-older')} disabled={!any} onclick={() => step('older')} />
  <IconButton icon="arrow-down" label={t('find-newer')} disabled={!any} onclick={() => step('newer')} />
  <IconButton icon="close" label={t('dialog-close')} onclick={onClose} />
</div>

<style>
  div {
    position: absolute;
    top: var(--space-1);
    right: var(--space-4);
    /* xterm.js の透明な canvas（z-index: 2）より上 */
    z-index: 3;
    display: flex;
    gap: var(--space-1);
    align-items: center;
    box-sizing: border-box;
    width: min(400px, calc(100% - 2 * var(--space-4)));
    padding: var(--space-1);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--panel);
    box-shadow: var(--shadow-float);
  }

  span {
    flex: none;
    color: var(--muted);
    font-size: var(--text-s);
    white-space: nowrap;
  }
</style>
