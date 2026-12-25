<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { agentsIn, recipients, type Agent } from '../../../app/agents.ts';
  import { getChanges, getFormat, getHost, getLayouts, getPlugins, getReviews, getTranslate } from '../../../app/context.ts';
  import Button from '../../../components/Button.svelte';
  import ContextMenu from '../../../components/ContextMenu.svelte';
  import Icon from '../../../components/Icon.svelte';
  import MenuList, { type MenuItem } from '../../../components/MenuList.svelte';
  import VirtualRows from '../../../components/VirtualRows.svelte';
  import { graphOf, type GraphRow, type Logged } from '../../../domain/history.ts';
  import CommitDetails from './CommitDetails.svelte';
  import CommitDialog, { type CommitAct } from './CommitDialog.svelte';
  import HistoryRow from './HistoryRow.svelte';

  /** タスクの作業フォルダの、コミットの履歴（ペインの種類 history）。選んだコミットの中身を、下に出す。 */
  let { task, data, focused, onData }: { task: number; data: unknown; focused: boolean; onData: (data: unknown) => void } = $props();
  const t = getTranslate();
  const format = getFormat();
  const host = getHost();
  const plugins = getPlugins();
  const layouts = getLayouts();
  const review = untrack(() => getReviews().of(task));
  const changes = untrack(() => getChanges().of(task));
  const { history } = changes;
  const id = $props.id();
  /** 1 行の高さ（px）。HistoryRow の CSS と同じ */
  const HEIGHT = 26;
  /** どのブランチも見せる */
  const all = $derived((data as { all?: unknown } | null)?.all === true);
  const { now } = $derived(history);
  /** null は、続きを読むボタン */
  const rows = $derived<(GraphRow | null)[]>([...graphOf(now?.commits ?? []), ...(now?.more ? [null] : [])]);
  const at = $derived(rows.findIndex((row) => row?.commit.id === history.chosen));
  const chosen = $derived(rows[at]?.commit ?? null);
  const times = new Intl.DateTimeFormat(document.documentElement.lang || undefined, { dateStyle: 'short', timeStyle: 'short' });
  /** 日付で表せる範囲（ミリ秒で 8.64e15 まで）の外の時刻が、書いてあることがある */
  const timeOf = ({ time }: Logged) => (Math.abs(time) <= 8.64e12 ? times.format(time * 1000) : '');
  let list = $state<ReturnType<typeof VirtualRows>>();
  let asking = $state.raw<{ commit: Logged; act: CommitAct } | null>(null);
  let agents = $state.raw<Agent[]>([]);

  onMount(() => changes.follow());
  /** 読んだときの範囲。まだなら null */
  let read: boolean | null = null;
  // 初めと、範囲を替えたときと、git の状態が変わったとき
  $effect(() => {
    void changes.round;
    const wanted = all;
    if (read === wanted && !(changes.touched?.has('.git') ?? true)) return;
    read = wanted;
    void history.load(wanted);
  });
  // 前に選んでいたものが見えるように
  onMount(() => void tick().then(() => at >= 0 && list?.reveal(at)));
  $effect(() => {
    if (focused) list?.focus();
  });

  async function move(index: number) {
    const last = rows.length - (now?.more ? 2 : 1);
    history.chosen = rows[Math.max(0, Math.min(last, index))]?.commit.id ?? null;
    await tick();
    list?.reveal(at);
  }

  const open = (commit: Logged, path: string | null = null) => changes.show({ kind: 'commit', id: commit.id }, path);

  function onkeydown(event: KeyboardEvent) {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const page = list?.page() ?? 1;
    const step = { ArrowDown: 1, ArrowUp: -1, PageDown: page, PageUp: -page, Home: -Infinity, End: Infinity }[event.key];
    if (step) void move(at < 0 ? 0 : at + step);
    else if (!chosen) return;
    else if (event.key === 'Enter') open(chosen);
    else if (event.key === 'Escape') history.chosen = null;
    else return;
    event.preventDefault();
  }

  function oncontextmenu(event: MouseEvent) {
    const row = rows[Number((event.target as Element).closest<HTMLElement>('[data-row]')?.dataset.row ?? -1)];
    if (!row) {
      event.preventDefault();
      return event.stopPropagation();
    }
    history.chosen = row.commit.id;
    // メニューを開くときに聞く
    void agentsIn(task, layouts, plugins.isAgent, t).then((found) => (agents = found), () => {});
  }

  const menu = $derived.by((): MenuItem[] => {
    const commit = chosen;
    if (!commit || !now) return [];
    const ask = (label: string, act: CommitAct, lined = false): MenuItem => ({ label, lined, onclick: () => (asking = { commit, act }) });
    const local = commit.refs.filter(({ kind, name }) => kind === 'branch' && name !== now.branch);
    const near = commit.refs.filter(({ kind, name }) => kind === 'remote' && !commit.refs.some((one) => one.kind === 'branch' && name.endsWith(`/${one.name}`)));
    const switches = [...local, ...near].map(({ kind, name }, i) => ask(t('history-switch', { branch: name }), { do: 'switch', branch: name, remote: kind === 'remote' }, !i));
    const explain = recipients(agents, plugins, t, (to) => void review.send(to, t('history-explain-request', { commit: commit.id, subject: commit.subject })));
    return [
      { label: t('change-open'), onclick: () => open(commit) },
      ...switches,
      ask(t('history-branch'), { do: 'branch' }, true),
      ask(t('history-detach'), { do: 'detach' }),
      ask(t('history-pick'), { do: 'pick', undo: false }),
      ask(t('history-undo'), { do: 'pick', undo: true }),
      ...(explain.length ? [{ label: t('history-explain'), lined: true, submenu: explain }] : []),
      { label: t('history-copy-id'), lined: true, onclick: () => host.copy(commit.id) },
      { label: t('history-copy-message'), onclick: () => void changes.port.message(task, commit.id).then(host.copy, () => {}) },
    ];
  });
  const scopes = $derived<MenuItem[]>([
    { label: t('history-own'), selected: !all, onclick: () => onData({ all: false }) },
    { label: t('history-all'), selected: all, onclick: () => onData({ all: true }) },
  ]);
</script>

<div class="pane">
  <div class="bar">
    <button type="button" popovertarget="{id}-scope" aria-haspopup="menu" aria-label="{t('history-scope')}: {all ? t('history-all') : t('history-own')}" onpointerdowncapture={(event) => event.preventDefault()}>
      <span>{all ? t('history-all') : t('history-own')}</span><Icon name="chevron-down" size={11} />
    </button>
    <MenuList id="{id}-scope" label={t('history-scope')} items={scopes} />
  </div>
  {#if history.error}
    <p role="alert">{format(history.error.key, history.error.args)}</p>
  {:else if rows.length}
    <ContextMenu label={chosen ? t('history-menu', { commit: chosen.id.slice(0, 7) }) : t('history-list')} items={menu}>
      <VirtualRows bind:this={list} {rows} height={HEIGHT} role="listbox" tabindex={0} aria-label={t('history-list')} aria-activedescendant={at >= 0 ? `${id}-${at}` : undefined} {onkeydown} {oncontextmenu}>
        {#snippet row(one: GraphRow | null, index: number)}
          {#if one}
            <HistoryRow id={`${id}-${index}`} row={one} {index} height={HEIGHT} time={timeOf(one.commit)} here={one.commit.id === now?.head} branch={now?.branch ?? null} selected={index === at} onpress={() => (history.chosen = one.commit.id)} />
          {:else}
            <div class="more"><Button label={t('history-more')} size="small" onclick={history.more} /></div>
          {/if}
        {/snippet}
      </VirtualRows>
    </ContextMenu>
    {#if chosen}<CommitDetails {changes} commit={chosen} time={timeOf(chosen)} onShow={(path) => open(chosen, path)} onClose={() => (history.chosen = null)} />{/if}
  {:else if now}
    <p>{t('history-no-commits')}</p>
  {/if}
</div>
{#if asking}<CommitDialog {changes} commit={asking.commit} act={asking.act} branch={now?.branch ?? now?.head?.slice(0, 7) ?? ''} onClose={() => (asking = null)} />{/if}

<style>
  .pane {
    container-type: inline-size;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
  }

  .bar {
    display: flex;
    flex: none;
    align-items: center;
    padding: var(--space-1) var(--space-2);
    border-block-end: 1px solid var(--line);
  }

  .bar button {
    display: flex;
    gap: 6px;
    align-items: center;
    height: 24px;
    padding-inline: var(--space-1);
    border-radius: var(--radius-s);
    font-size: var(--text-m);
  }

  .bar button:hover {
    background: var(--raised);
  }

  .more {
    padding: 2px var(--space-3);
  }

  p {
    display: grid;
    flex: 1;
    place-items: center;
    margin: 0;
    padding: var(--space-4);
    color: var(--muted);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
    text-align: center;
  }
</style>
