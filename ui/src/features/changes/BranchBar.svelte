<script lang="ts">
  import type { TaskChanges } from '../../app/changes.svelte.ts';
  import { getSettings, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import Icon from '../../components/Icon.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import MenuList, { type MenuItem } from '../../components/MenuList.svelte';
  import { split, type Changes, type Discarded } from '../../domain/changes.ts';
  import BranchDialog from './BranchDialog.svelte';
  import ReplaceDialog from './ReplaceDialog.svelte';
  import UpdateDialog from './UpdateDialog.svelte';

  /** 今いるブランチと、起点との差。リモートとのやりとりと、見せ方を選ぶメニュー。 */
  let { changes, now, filtering, onFilter, onDiscardAll }: { changes: TaskChanges; now: Changes; filtering: boolean; onFilter: () => void; onDiscardAll: () => void } = $props();
  const t = getTranslate();
  const settings = getSettings();
  const id = $props.id();
  /** 元に戻せるものを、並べる数 */
  const LISTED = 100;
  let asking = $state<'branch' | 'base' | 'replace' | 'update' | null>(null);
  let kept = $state.raw<Discarded[]>([]);
  const { branch, upstream, base, doing } = $derived(now);
  const { tree } = $derived(settings.config.changes);
  const busy = $derived(!!changes.busy);
  const timeOf = (time: number) => new Intl.DateTimeFormat(document.documentElement.lang || undefined, { month: 'numeric', day: 'numeric', hour: 'numeric', minute: '2-digit' }).format(time);

  /** メニューを開くときに聞く */
  const look = async () => void (kept = await changes.port.discarded(changes.task).catch(() => []));
  const act = (what: 'fetch' | 'pull' | 'push' | 'sync') => void changes.act({ do: what });

  const items = $derived.by((): MenuItem[] => {
    const items: MenuItem[] = [];
    if (now.remote) {
      items.push({ label: t('change-fetch'), onclick: () => act('fetch') });
      if (upstream?.tip) items.push({ label: t('change-pull-now'), onclick: () => act('pull') }, { label: t('change-push-now'), onclick: () => act('push') }, { label: t('change-sync-now'), onclick: () => act('sync') });
      else if (branch) items.push({ label: t('change-publish'), onclick: () => act('push') });
      if (upstream?.rewritten) items.push({ label: t('change-replace'), onclick: () => (asking = 'replace') });
    }
    if (base && !doing) items.push({ label: t('change-update', { branch: base.name }), onclick: () => (asking = 'update') });
    if (now.head) items.push({ label: t('change-base-choose'), onclick: () => (asking = 'base') });
    if (now.head && !doing) items.push({ label: t('change-amend'), lined: true, onclick: () => void changes.amend() });
    items.push({ label: t('change-as-tree'), lined: true, selected: tree, onclick: () => void settings.set('changes', { tree: true }) }, { label: t('change-as-list'), selected: !tree, onclick: () => void settings.set('changes', { tree: false }) });
    const restore = kept.slice(0, LISTED).map(({ id, time, paths }) => ({
      label: t('change-kept', { time: timeOf(time), file: split(paths[0] ?? '').name, count: paths.length - 1 }),
      onclick: () => void changes.act({ do: 'restore', id }),
    }));
    const loose = now.files.some(({ area }) => area === 'unstaged' || area === 'untracked');
    if (loose) items.push({ label: t('change-discard-all'), lined: true, onclick: onDiscardAll });
    if (restore.length) items.push({ label: t('change-restore-kept'), lined: !loose, submenu: restore });
    return items;
  });
</script>

<div class="bar">
  <button type="button" class="branch" aria-label={t('change-branch', { branch: branch ?? doing?.branch ?? now.head?.slice(0, 7) ?? '' })} data-tooltip={branch ? branch : t('change-branch-none')} disabled={busy} onclick={() => (asking = 'branch')}>
    <Icon name="branch" size={13} />
    <span>{branch ?? doing?.branch ?? now.head?.slice(0, 7) ?? ''}</span>
    <Icon name="chevron-down" size={11} />
  </button>
  <IconButton icon="search" label={t('change-filter')} aria-pressed={filtering} onclick={onFilter} />
  <IconButton icon="more" label={t('change-menu')} popovertarget={id} aria-haspopup="menu" onpointerdown={look} />
  <MenuList {id} label={t('change-menu')} {items} />
</div>
{#if base && base.name !== upstream?.name && (base.ahead || base.behind)}
  <div class="base">
    <button type="button" data-tooltip={t('change-base-detail', { branch: base.name, ahead: base.ahead, behind: base.behind })} onclick={() => (asking = 'base')}>{t('change-base', { branch: base.name, ahead: base.ahead, behind: base.behind })}</button>
    {#if base.behind && !doing}<Button label={t('change-update-short')} size="small" disabled={busy} onclick={() => (asking = 'update')} />{/if}
  </div>
{/if}
{#if upstream?.rewritten && !doing}
  <div class="base">
    <span>{t('change-rewritten', { branch: upstream.name })}</span>
    <Button label={t('change-replace')} size="small" disabled={busy} onclick={() => (asking = 'replace')} />
  </div>
{/if}
{#if asking === 'branch' || asking === 'base'}<BranchDialog {changes} {now} base={asking === 'base'} onClose={() => (asking = null)} />{/if}
{#if asking === 'replace' && upstream}<ReplaceDialog {changes} {upstream} onClose={() => (asking = null)} />{/if}
{#if asking === 'update'}<UpdateDialog {changes} {now} onClose={() => (asking = null)} />{/if}

<style>
  .bar {
    display: flex;
    flex: none;
    gap: 2px;
    align-items: center;
    padding: var(--space-1) var(--space-1) var(--space-1) var(--space-2);
  }

  .branch {
    display: flex;
    flex: 1;
    gap: 6px;
    align-items: center;
    min-width: 0;
    height: 24px;
    padding-inline: var(--space-1);
    border-radius: var(--radius-s);
    font-size: var(--text-m);
  }

  .branch:hover:enabled {
    background: var(--raised);
  }

  .branch span,
  .base button,
  .base span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .base {
    display: flex;
    flex: none;
    gap: var(--space-2);
    align-items: center;
    min-height: 24px;
    padding: 0 var(--space-2) var(--space-1) var(--space-3);
    color: var(--muted);
    font-size: var(--text-s);
  }

  .base span,
  .base > button {
    flex: 1;
    min-width: 0;
    text-align: start;
  }

  .base > button:hover {
    color: var(--fg);
  }
</style>
