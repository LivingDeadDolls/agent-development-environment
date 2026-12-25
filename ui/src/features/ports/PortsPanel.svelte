<script lang="ts">
  import { onMount } from 'svelte';
  import { getAttempt, getFormat, getHost, getServers, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Dialog from '../../components/Dialog.svelte';
  import Icon from '../../components/Icon.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import type { Message } from '../../domain/translate.ts';
  import type { Server } from '../../ports/server.ts';

  /** 動いているサーバー（待ち受けているポート）の一覧。開いているタスクのものを、上に出す。 */
  let { task, focused }: { task: number; focused: boolean } = $props();
  const t = getTranslate();
  const format = getFormat();
  const host = getHost();
  const servers = getServers();
  const workspace = getWorkspace();
  const attempt = getAttempt();
  /** 読み直す間隔（ms） */
  const EVERY = 3000;

  /** 読み終えるまで null */
  let all = $state.raw<Server[] | null>(null);
  let error = $state.raw<Message | null>(null);
  /** 終了させてよいかを確かめているもの */
  let asking = $state.raw<Server | null>(null);
  /** 終わるのを待っているもの */
  let ending = $state.raw<number[]>([]);
  let list = $state<HTMLElement>();

  const taskOf = ({ tab }: Server) => (tab === null ? null : Number(tab.split('.')[0]));
  const groups = $derived.by(() => {
    const of = (belongs: (of: number | null) => boolean) => (all ?? []).filter((server) => belongs(taskOf(server)));
    return [
      { title: t('ports-here'), rows: of((of) => of === task) },
      { title: t('ports-tasks'), rows: of((of) => of !== null && of !== task) },
      { title: t('ports-apps'), rows: of((of) => of === null) },
    ].filter(({ rows }) => rows.length);
  });
  /** ほかのタスクのものなら、そのプロジェクトとタスク */
  function place(server: Server): string {
    const found = workspace.board.tasks.find(({ id }) => id === taskOf(server));
    if (!found || found.id === task) return '';
    return t('running-place', { project: workspace.board.projects.find(({ id }) => id === found.project)?.name ?? '', task: found.title });
  }

  async function load() {
    try {
      all = await servers.list();
      error = null;
    } catch (e) {
      error = toMessage(e);
    }
  }
  onMount(() => {
    let timer = 0;
    let closed = false;
    const follow = async () => {
      // 窓が隠れている間は、調べない
      if (!document.hidden) await load();
      if (!closed) timer = window.setTimeout(follow, EVERY);
    };
    void follow();
    return () => {
      closed = true;
      clearTimeout(timer);
    };
  });
  $effect(() => {
    if (focused) list?.querySelector('button')?.focus();
  });

  const fail = (e: unknown) => void (workspace.error = toMessage(e));
  async function end(server: Server) {
    ending = [...ending, server.pid];
    try {
      await servers.stop(server);
      await load();
    } finally {
      ending = ending.filter((pid) => pid !== server.pid);
    }
  }
  /** ほかのアプリのものは、確かめてから */
  function stop(server: Server) {
    if (server.tab === null) asking = server;
    else void end(server).catch(fail);
  }
  /** 上下の矢印で、行を移る */
  function onkeydown(event: KeyboardEvent) {
    const move = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    const rows = [...(list?.querySelectorAll<HTMLElement>('.open') ?? [])];
    const at = rows.findIndex((row) => row.parentElement!.contains(document.activeElement));
    if (!move || at < 0) return;
    event.preventDefault();
    rows[at + move]?.focus();
  }
</script>

{#if error}
  <p role="alert">{format(error.key, error.args)}</p>
{:else if all && !groups.length}
  <p>{t('ports-none')}</p>
{:else}
  <div class="list" role="presentation" bind:this={list} {onkeydown}>
    {#each groups as { title, rows } (title)}
      <h3>{title}</h3>
      <ul>
        {#each rows as server (`${server.port} ${server.pid}`)}
          {const where = $derived(place(server))}
          <li class={{ ending: ending.includes(server.pid) }}>
            <button type="button" class="open" data-tooltip={t('ports-open', { url: server.url })} aria-label={`${server.port} ${server.command}`} onclick={() => void servers.open(server, task).catch(fail)}>
              <b>{server.port}</b>
              <span class="command">{server.command}</span>
              {#if where}<span class="place">{where}</span>{/if}
            </button>
            {#if server.shared}<span class="shared" role="img" aria-label={t('ports-shared')} data-tooltip={t('ports-shared')}><Icon name="wifi" size={12} /></span>{/if}
            <span class="tools">
              <IconButton icon="globe" label={t('ports-open-outside')} onclick={() => void servers.openOutside(server).catch(fail)} />
              <IconButton icon="copy" label={t('port-copy')} onclick={() => host.copy(server.url)} />
              {#if server.tab}<IconButton icon="terminal" label={t('ports-tab')} onclick={() => host.showTab(server.tab!)} />{/if}
              <IconButton icon="close" label={t('ports-stop', { command: server.command })} disabled={ending.includes(server.pid)} onclick={() => stop(server)} />
            </span>
          </li>
        {/each}
      </ul>
    {/each}
  </div>
{/if}
{#if asking}
  {const server = $derived(asking)}
  <Dialog title={t('port-stop-title', { program: server.command, port: server.port })} submit={t('port-stop-submit')} cancel={t('dialog-cancel')} danger run={() => attempt(() => end(server))} onClose={() => (asking = null)}>
    {t('ports-stop-detail')}
  </Dialog>
{/if}

<style>
  .list {
    flex: 1;
    overflow-y: auto;
    padding-block: var(--space-1);
  }

  h3 {
    margin: 0;
    padding: var(--space-2) var(--space-3) var(--space-1);
    color: var(--muted);
    font-size: var(--text-s);
    font-weight: 600;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    height: 28px;
    padding-inline-end: var(--space-1);
  }

  li:hover,
  li:focus-within {
    background: color-mix(in srgb, var(--raised) 50%, transparent);
  }

  .ending {
    opacity: 0.5;
  }

  .open {
    display: flex;
    flex: 1;
    gap: var(--space-2);
    align-items: baseline;
    overflow: hidden;
    align-self: stretch;
    line-height: 28px;
    padding-inline-start: var(--space-3);
    color: var(--fg);
    font-size: var(--text-m);
    text-align: start;
    white-space: nowrap;
  }

  b {
    flex: none;
    min-width: 5ch;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .command {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .place {
    flex: 1 1 40%;
    overflow: hidden;
    color: var(--muted);
    font-size: var(--text-s);
    text-overflow: ellipsis;
  }

  .shared {
    display: grid;
    flex: none;
    place-items: center;
    width: 24px;
    height: 24px;
    color: var(--muted);
  }

  .tools {
    display: flex;
    flex: none;
  }

  /* 見えなくても、読み上げからは押せるように、消さずに畳む */
  li:not(:hover, :focus-within) .tools {
    overflow: hidden;
    width: 0;
  }

  p {
    margin: 0;
    padding: var(--space-3);
    color: var(--muted);
    font-size: var(--text-m);
  }
</style>
