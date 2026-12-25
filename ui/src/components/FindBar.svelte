<script module lang="ts">
  export interface FindOptions {
    caseSensitive: boolean;
    regex: boolean;
  }
  /** 最後に選んだ探し方。閉じても、ほかのタブでも同じ */
  const chosen = $state<FindOptions>({ caseSensitive: false, regex: false });
</script>

<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import type { Translate } from '../domain/translate.ts';
  import IconButton from './IconButton.svelte';
  import SearchField from './SearchField.svelte';

  /** ターミナルの出力と会話の、右上に重ねる検索欄。新しいもの（下）から、古いほう（上）へ探していく。 */
  interface Props {
    t: Translate;
    label: string;
    /** 見つかった数と、今いる所（1 から。多すぎて数えないときは 0） */
    found: { count: number; index: number };
    /** 探し方（大文字と小文字の区別、正規表現）を選べる */
    options?: boolean;
    /** 初めから入れておく文字 */
    first?: string;
    onFind: (text: string, direction: 'older' | 'newer', options: FindOptions) => void;
    onClose: () => void;
  }
  let { t, label, found, options = false, first = '', onFind, onClose }: Props = $props();
  let text = $state(untrack(() => first));
  /** 書きかけの正規表現（閉じていないかっこなど） */
  const invalid = $derived.by(() => {
    try {
      return options && chosen.regex && !new RegExp(text);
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
  <SearchField {label} bind:value={text} oninput={() => find('older')} {onkeydown} />
  <span role="status">
    {#if !text}{:else if invalid}{t('find-invalid')}{:else if !found.count}{t('find-none')}{:else if found.index}{t('find-count', found)}{:else}{t('find-many', { count: found.count })}{/if}
  </span>
  {#if options}
    <IconButton icon="letter-case" label={t('find-case')} aria-pressed={chosen.caseSensitive} onclick={() => toggle('caseSensitive')} />
    <IconButton icon="regex" label={t('find-regex')} aria-pressed={chosen.regex} onclick={() => toggle('regex')} />
  {/if}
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
