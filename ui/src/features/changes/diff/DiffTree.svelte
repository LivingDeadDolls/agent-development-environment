<script lang="ts">
  import { kindLabel } from '../../../app/change-label.ts';
  import { getTranslate } from '../../../app/context.ts';
  import ChangeMark from '../../../components/ChangeMark.svelte';
  import Icon from '../../../components/Icon.svelte';
  import { changeRows, type ChangedFile } from '../../../domain/changes.ts';
  import { shownName } from '../../../domain/files.ts';

  /** 差分の横に出す、変わったファイルの木。押すと、そのファイルへ移る。current は、見ているファイルのパス。 */
  let { files, current, onShow }: { files: { file: ChangedFile; viewed: boolean }[]; current: string | null; onShow: (path: string) => void } = $props();
  const t = getTranslate();
  let closed = $state.raw<ReadonlySet<string>>(new Set());
  const rows = $derived(changeRows(files.map(({ file }) => ({ ...file, area: 'committed' })), true, closed));
  const viewed = $derived(new Set(files.flatMap((one) => (one.viewed ? [one.file.path] : []))));
  const toggle = (id: string) => (closed = closed.has(id) ? new Set([...closed].filter((one) => one !== id)) : new Set([...closed, id]));
</script>

<nav aria-label={t('change-list')}>
  <!-- 消してから作り直したものは、同じ名前で 2 つ並ぶ -->
  {#each rows as row, i (i)}
    {#if row.type === 'folder'}
      <button type="button" style:--depth={row.depth} aria-expanded={row.open} onclick={() => toggle(row.id)}>
        <span class={['chevron', { open: row.open }]}><Icon name="chevron-right" size={11} /></span><span class="name">{shownName(row.name)}</span>
      </button>
    {:else if row.type === 'file'}
      <button type="button" style:--depth={row.depth} aria-current={row.file.path === current ? 'true' : undefined} data-tooltip={row.file.path} onclick={() => onShow(row.file.path)}>
        <ChangeMark area={row.file.area} kind={row.file.kind} label={kindLabel(t, row.file)} /><span class="name">{shownName(row.name)}</span>
        {#if viewed.has(row.file.path)}<span role="img" aria-label={t('diff-viewed')}><Icon name="check" size={11} /></span>{/if}
      </button>
    {/if}
  {/each}
</nav>

<style>
  nav {
    flex: none;
    overflow-y: auto;
    box-sizing: border-box;
    width: min(220px, 40%);
    padding-block: var(--space-1);
    border-inline-end: 1px solid var(--line);
  }

  button {
    display: flex;
    gap: 6px;
    align-items: center;
    box-sizing: border-box;
    width: 100%;
    height: 24px;
    padding-inline: calc(var(--space-2) + var(--depth) * 12px) var(--space-2);
    font-size: var(--text-m);
    text-align: start;
  }

  button:hover {
    background: color-mix(in srgb, var(--raised) 50%, transparent);
  }

  [aria-current] {
    background: var(--raised);
  }

  .chevron {
    display: grid;
    flex: none;
    place-items: center;
    width: 14px;
    color: var(--muted);
  }

  .open {
    rotate: 90deg;
  }

  .name {
    overflow: hidden;
    flex: 1;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  [role='img'] {
    color: var(--accent);
  }
</style>
