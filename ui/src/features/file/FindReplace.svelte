<script lang="ts">
  import { closeSearchPanel, findNext, findPrevious, getSearchQuery, replaceAll, replaceNext, SearchQuery, setSearchQuery } from '@codemirror/search';
  import { EditorView } from '@codemirror/view';
  import { onMount, untrack } from 'svelte';
  import Button from '../../components/Button.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import SearchField from '../../components/SearchField.svelte';
  import Toggle from '../../components/Toggle.svelte';
  import type { Translate } from '../../domain/translate.ts';

  /** ファイルの中を探して、置き換える欄。CodeMirror の中に置くので、文は props で受け取る。changed は、中身か選んだ所が変わった回数。 */
  let { view, t, changed }: { view: EditorView; t: Translate; changed: { count: number } } = $props();
  /** これより多ければ、数えない */
  const MOST = 1000;
  const first = untrack(() => getSearchQuery(view.state));
  let text = $state(first.search);
  let instead = $state(first.replace);
  let exact = $state(first.caseSensitive);
  let word = $state(first.wholeWord);
  let regex = $state(first.regexp);
  let replacing = $state(false);
  let bar: HTMLDivElement;
  const query = $derived(new SearchQuery({ search: text, replace: instead, caseSensitive: exact, wholeWord: word, regexp: regex, literal: !regex }));
  /** 探し始めた所。打つたびに、ここから見て次のものを見せる */
  const { from: start } = untrack(() => view.state.selection.main);
  let typing = false;
  $effect(() => {
    view.dispatch({ effects: setSearchQuery.of(query) });
    // 開いただけでは、動かさない
    if (typing && query.valid) {
      const next = query.getCursor(view.state, start).next();
      const { done, value } = next.done ? query.getCursor(view.state).next() : next;
      if (!done) view.dispatch({ selection: { anchor: value.from, head: value.to }, effects: EditorView.scrollIntoView(value.from, { y: 'center' }) });
    }
    typing = true;
  });

  /** 見つかった数と、今いる所（1 から） */
  const found = $derived.by(() => {
    void changed.count;
    if (!query.valid) return null;
    const { from, to } = view.state.selection.main;
    let [count, index] = [0, 0];
    const all = query.getCursor(view.state);
    for (let one = all.next(); !one.done && count <= MOST; one = all.next()) {
      count++;
      if (one.value.from === from && one.value.to === to) index = count;
    }
    return { count, index };
  });

  /** 欄に戻る。again なら、選んでいる文字（1 行のとき）を探す */
  export function focus(again = false) {
    const { from, to } = view.state.selection.main;
    const chosen = view.state.sliceDoc(from, to);
    if (again && chosen && !chosen.includes('\n')) text = chosen;
    const input = bar.querySelector('input');
    input?.focus();
    input?.select();
  }
  onMount(() => focus());

  function onkeydown(event: KeyboardEvent) {
    // 日本語の変換の途中のキーと、メニューのキーは、ここでは受けない
    if (event.isComposing || event.keyCode === 229 || event.metaKey) return;
    if (event.key === 'Escape') {
      closeSearchPanel(view);
      view.focus();
    } else if (event.key === 'Enter') {
      if ((event.target as HTMLElement).closest('.replace')) replaceNext(view);
      else if (event.shiftKey) findPrevious(view);
      else findNext(view);
    } else return;
    event.preventDefault();
    event.stopPropagation();
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div bind:this={bar} class="bar" role="search" {onkeydown}>
  <div class="line">
    <IconButton icon={replacing ? 'chevron-down' : 'chevron-right'} size={12} label={t('find-replace-toggle')} aria-expanded={replacing} onclick={() => (replacing = !replacing)} />
    <SearchField label={t('file-find')} bind:value={text} />
    <Toggle text="Aa" label={t('find-case')} bind:on={exact} />
    <Toggle text="ab|" label={t('find-word')} bind:on={word} />
    <Toggle text=".*" label={t('find-regex')} bind:on={regex} />
    <span role="status">
      {#if !text}{:else if !found}{t('find-invalid')}{:else if !found.count}{t('find-none')}{:else if found.count > MOST}{t('find-many', { count: MOST })}{:else}{t('find-count', found)}{/if}
    </span>
    <IconButton icon="arrow-up" label={t('find-previous')} disabled={!found?.count} onclick={() => findPrevious(view)} />
    <IconButton icon="arrow-down" label={t('find-next')} disabled={!found?.count} onclick={() => findNext(view)} />
    <IconButton icon="close" label={t('dialog-close')} onclick={() => (closeSearchPanel(view), view.focus())} />
  </div>
  {#if replacing}
    <div class="line replace">
      <SearchField label={t('find-instead')} bind:value={instead} />
      <Button label={t('find-replace')} size="small" disabled={!found?.count || view.state.readOnly} onclick={() => replaceNext(view)} />
      <Button label={t('find-replace-all')} size="small" disabled={!found?.count || view.state.readOnly} onclick={() => replaceAll(view)} />
    </div>
  {/if}
</div>

<style>
  .bar {
    display: grid;
    gap: var(--space-1);
    padding: var(--space-1) var(--space-2);
    border-block-end: 1px solid var(--line);
    background: var(--panel);
  }

  .line {
    display: flex;
    gap: var(--space-1);
    align-items: center;
  }

  .replace {
    padding-inline-start: 28px;
  }

  span {
    min-width: 64px;
    color: var(--muted);
    font-size: var(--text-s);
    text-align: end;
    white-space: nowrap;
  }
</style>
