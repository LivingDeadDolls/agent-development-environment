<script lang="ts">
  import { on } from 'svelte/events';
  import CommitGraph from '../../../components/CommitGraph.svelte';
  import Icon from '../../../components/Icon.svelte';
  import type { GraphRow } from '../../../domain/history.ts';

  /** 履歴の 1 行。here は、今いるコミット、branch は、今いるブランチ。 */
  interface Props {
    id: string;
    row: GraphRow;
    index: number;
    height: number;
    time: string;
    here: boolean;
    branch: string | null;
    selected: boolean;
    onpress: () => void;
  }
  let { id, row, index, height, time, here, branch, selected, onpress }: Props = $props();
  /** 名前を並べる数。残りは、数だけを出す */
  const NAMED = 3;
  const { commit } = $derived(row);
  // 今いるブランチは、いつも見えるように
  const refs = $derived(commit.refs.toSorted((a, b) => Number(b.name === branch) - Number(a.name === branch)));
  const rest = $derived(refs.slice(NAMED));
</script>

<!-- onclick で受けない理由は、features/files/FileRow.svelte と同じ -->
<div {id} class={['row', { selected }]} role="option" aria-selected={selected} aria-label="{commit.subject} {commit.author} {time}" data-row={index} style:height="{height}px" {@attach (el: HTMLElement) => on(el, 'click', onpress)}>
  <CommitGraph {row} {height} {here} />
  {#each refs.slice(0, NAMED) as { kind, name } (`${kind} ${name}`)}
    <span class={['ref', { current: kind === 'branch' && name === branch, remote: kind === 'remote' }]} data-tooltip={name}><Icon name={kind === 'tag' ? 'tag' : 'branch'} size={10} /><span>{name}</span></span>
  {/each}
  {#if rest.length}<span class="ref" data-tooltip={rest.map(({ name }) => name).join('\n')}>+{rest.length}</span>{/if}
  <span class="subject" data-tooltip={commit.subject}>{commit.subject}</span>
  <span class="author">{commit.author}</span>
  <time>{time}</time>
</div>

<style>
  .row {
    display: flex;
    gap: 6px;
    align-items: center;
    padding-inline: var(--space-2) var(--space-3);
    font-size: var(--text-m);
    white-space: nowrap;
  }

  .row:hover {
    background: color-mix(in srgb, var(--raised) 50%, transparent);
  }

  .selected,
  .selected:hover {
    background: var(--raised);
  }

  /* 一覧がキーボードの相手のとき */
  :global([role='listbox']:focus) .selected {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }

  .ref {
    display: flex;
    flex: none;
    gap: 3px;
    align-items: center;
    max-width: 180px;
    padding: 1px 6px;
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    background: var(--panel);
    font-size: var(--text-s);
  }

  .ref :global(svg) {
    flex: none;
  }

  .remote {
    color: var(--muted);
  }

  .current {
    border-color: var(--focus);
    color: var(--focus);
  }

  .ref span,
  .subject,
  .author {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .subject {
    flex: 1;
    min-width: 80px;
  }

  .author,
  time {
    flex: none;
    max-width: 120px;
    color: var(--muted);
    font-size: var(--text-s);
  }

  /* 狭いときは、題だけにする。ほかは、選ぶと下に出る */
  @container (inline-size < 560px) {
    .author,
    time {
      display: none;
    }

    .ref {
      max-width: 96px;
    }
  }
</style>
