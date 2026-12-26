<script lang="ts">
  import { on } from 'svelte/events';
  import { getTranslate } from '../../app/context.ts';
  import FileIcon from '../../components/FileIcon.svelte';
  import Icon from '../../components/Icon.svelte';
  import { shownName, type Row } from '../../domain/files.ts';

  /** ファイルの一覧の 1 行。data-row は、何行目か（右クリックは、一覧のほうで受ける）。 */
  interface Props {
    id: string;
    row: Row;
    index: number;
    /** キーボードのある行 */
    current: boolean;
    selected: boolean;
    /** ここへ落とそうとしている */
    over: boolean;
    onpress: (event: MouseEvent) => void;
  }
  let { id, row, index, current, selected, over, onpress }: Props = $props();
  const t = getTranslate();
  const name = $derived(shownName(row.name));
  const marks = $derived({
    added: { letter: t('file-mark-letter-added'), label: t('file-mark-added') },
    changed: { letter: t('file-mark-letter-changed'), label: t('file-mark-changed') },
    conflicted: { letter: t('file-mark-letter-conflicted'), label: t('file-mark-conflicted') },
  });
  const mark = $derived(row.mark && marks[row.mark]);
</script>

<!-- 名前は、git の状態も合わせて読み上げる。
     onclick で受けないのは、Svelte が画面の根元でまとめて受けるため。WebKit は、押せるものとみなさず、読み上げの操作で押せない -->
<div
  {id}
  class={['row', row.mark, { current, selected, over, ignored: row.ignored }]}
  role="treeitem"
  aria-level={row.depth + 1}
  aria-expanded={row.folder ? row.open : undefined}
  aria-selected={selected}
  aria-label={row.more ? undefined : mark ? `${name} ${mark.label}` : name}
  data-row={index}
  style:--depth={row.depth}
  {@attach (el: HTMLElement) => on(el, 'click', (event) => onpress(event))}
>
  {#if row.more}
    <span class="icon"></span><span class="name">{t('file-tree-more', { count: row.more })}</span>
  {:else}
    <span class={['icon', { open: row.open }]}>{#if row.folder}<Icon name="chevron-right" size={12} />{:else}<FileIcon {name} />{/if}</span>
    <span class="name" data-tooltip={name}>{name}</span>
    {#if row.link}<span class="link"><Icon name="box-out" size={10} /></span>{/if}
    <!-- フォルダの印は、中のどれかが変わったこと。文字は、ファイルにだけ出す -->
    {#if mark && !row.folder}<span class="mark" data-tooltip={mark.label}>{mark.letter}</span>{/if}
  {/if}
</div>

<style>
  .row {
    display: flex;
    gap: var(--space-1);
    align-items: center;
    box-sizing: border-box;
    /* FilesPanel の HEIGHT と同じ */
    height: 24px;
    padding-inline: calc(var(--space-2) + var(--depth) * 12px) var(--space-2);
    font-size: var(--text-m);
  }

  .row:hover {
    background: color-mix(in srgb, var(--raised) 50%, transparent);
  }

  .selected,
  .selected:hover {
    background: var(--raised);
  }

  /* 一覧がキーボードの相手のとき */
  :global([role='tree']:focus) .current,
  .over {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }

  .icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 14px;
    color: var(--muted);
    transition: rotate 150ms;
  }

  .open {
    rotate: 90deg;
  }

  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    /* 名前の中の、続いた空白も見せる */
    white-space: pre;
  }

  .link {
    color: var(--muted);
  }

  .mark {
    margin-inline-start: auto;
    font-size: var(--text-xs);
    font-weight: 600;
  }

  .added {
    color: var(--done);
  }

  .changed {
    color: var(--warn);
  }

  .conflicted {
    color: var(--err);
  }

  .ignored {
    color: var(--muted);
    opacity: 0.7;
  }
</style>
