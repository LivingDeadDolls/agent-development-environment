<script lang="ts">
  import { onMount } from 'svelte';
  import { getLayouts, getTranslate, getWorkspace } from '../../app/context.ts';
  import { terminalTitle } from '../../app/terminal-title.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Button from '../../components/Button.svelte';
  import { single } from '../../components/clicks.ts';
  import Dialog from '../../components/Dialog.svelte';
  import { labelOf, type Running } from '../../domain/layout.ts';
  import CloseTabDialog from './CloseTabDialog.svelte';

  /** 動いているターミナルの一覧。止めると、そのペインも閉じる。onStop は、止めたとき。 */
  let { onStop, onClose }: { onStop: () => void; onClose: () => void } = $props();
  const t = getTranslate();
  const layouts = getLayouts();
  const workspace = getWorkspace();

  /** 読み終えるまで null */
  let all = $state.raw<Running[] | null>(null);
  /** 止めてよいかを確かめているもの */
  let asking = $state.raw<Running | null>(null);

  const title = (terminal: Running) => terminalTitle(t, labelOf(terminal, all?.filter((other) => other.task === terminal.task) ?? []));
  function place({ task }: Running): string {
    const found = workspace.board.tasks.find((other) => other.id === task);
    const project = workspace.board.projects.find((other) => other.id === found?.project);
    return t('running-place', { project: project?.name ?? '', task: found?.title ?? '' });
  }

  async function attempt(act: () => Promise<void>) {
    try {
      await act();
    } catch (e) {
      workspace.error = toMessage(e);
      onClose();
    }
  }
  /** 使っている CPU（%。1 つのコアを使い切ると 100）。2 回目に読んだときから分かる */
  let cpu = $state.raw<Record<string, number>>({});
  let read = 0;
  const load = () =>
    attempt(async () => {
      const now = await layouts.running();
      const [before, since] = [all, performance.now() - read];
      read += since;
      const used = ({ task, pane, cpu }: Running) => {
        const last = before?.find((one) => one.task === task && one.pane === pane);
        // 途中で終わったプロセスの分だけ、減ることがある
        return last ? [[`${task}.${pane}`, Math.max(0, Math.round(((cpu - last.cpu) / since) * 100))]] : [];
      };
      [all, cpu] = [now, Object.fromEntries(now.flatMap(used))];
    });
  const stop = ({ task, pane }: Running) =>
    attempt(async () => {
      await layouts.closePane(task, pane);
      onStop();
      all = all?.filter((other) => other.task !== task || other.pane !== pane) ?? null;
    });
  // 一覧を出した後で、動き始めていることがある
  const end = single(
    (terminal: Running) =>
      void attempt(async () => {
        if (await layouts.panesBusy(terminal.task, [terminal.pane])) asking = terminal;
        else await stop(terminal);
      }),
  );
  const stopAsked = async () => {
    if (asking) await stop(asking);
  };

  onMount(() => {
    let timer = 0;
    let closed = false;
    const follow = async () => {
      await load();
      if (!closed) timer = window.setTimeout(follow, 2000);
    };
    void follow();
    return () => {
      closed = true;
      clearTimeout(timer);
    };
  });
</script>

<Dialog title={t('running-title')} cancel={t('dialog-close')} {onClose}>
  {#if all?.length}
    <ul>
      {#each all as terminal (`${terminal.task}.${terminal.pane}`)}
        <li>
          <span class="name"><b>{title(terminal)}</b>{place(terminal)}</span>
          <span class="used">
            {#if cpu[`${terminal.task}.${terminal.pane}`] !== undefined}{t('running-cpu', { percent: cpu[`${terminal.task}.${terminal.pane}`] })}{/if}
            {t('running-memory', { size: Math.round(terminal.memory / 1e6) })}
          </span>
          <span class={{ busy: terminal.busy }}>{terminal.busy ? t('running-busy') : t('running-idle')}</span>
          <Button label={t('running-stop')} size="small" onclick={(event) => end(event, terminal)} />
        </li>
      {/each}
    </ul>
  {:else if all}
    <p>{t('running-none')}</p>
  {/if}
</Dialog>
{#if asking}
  <CloseTabDialog title={title(asking)} count={1} run={stopAsked} onClose={() => (asking = null)} />
{/if}

<style>
  ul {
    overflow-y: auto;
    max-height: 50vh;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    gap: var(--space-3);
    align-items: center;
    padding-block: var(--space-2);
    font-size: var(--text-m);
  }

  li + li {
    border-block-start: 1px solid var(--line);
  }

  .name {
    flex: 1;
    overflow: hidden;
    color: var(--muted);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  b {
    margin-inline-end: var(--space-2);
    color: var(--fg);
    font-weight: 600;
  }

  span {
    color: var(--muted);
  }

  .used {
    font-size: var(--text-s);
    font-variant-numeric: tabular-nums;
  }

  .busy {
    color: var(--fg);
  }

  p {
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
  }
</style>
