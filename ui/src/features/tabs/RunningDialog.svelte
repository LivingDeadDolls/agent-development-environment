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
    return t('running-place', { project: project?.name ?? '', task: found?.home ? t('task-home') : (found?.title ?? '') });
  }

  async function attempt(act: () => Promise<void>) {
    try {
      await act();
    } catch (e) {
      workspace.error = toMessage(e);
      onClose();
    }
  }
  const load = () => attempt(async () => void (all = await layouts.running()));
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

  onMount(load);
</script>

<Dialog title={t('running-title')} cancel={t('dialog-close')} {onClose}>
  {#if all?.length}
    <ul class="steady">
      {#each all as terminal (`${terminal.task}.${terminal.pane}`)}
        <li>
          <span class="name"><b>{title(terminal)}</b>{place(terminal)}</span>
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
    max-height: 50vh;
    margin: 0 calc(-1 * var(--space-2)) 0 0;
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

  .busy {
    color: var(--fg);
  }

  p {
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
  }
</style>
