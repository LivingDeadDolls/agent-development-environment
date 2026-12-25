<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { getAttempt, getPlugins, getProjects, getTranslate, getWorkspace } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import Icon from '../../components/Icon.svelte';
  import Switch from '../../components/Switch.svelte';
  import type { Project } from '../../domain/workspace.ts';

  /**
   * 初めて開いたときの案内。フォルダと、使うエージェントを選び、最初のタスクを作る画面へ進む。
   * 閉じると onClose が呼ばれる。タスクを作るなら、そのプロジェクトを渡す。
   */
  let { onClose }: { onClose: (project: Project | null) => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  const plugins = getPlugins();
  const projects = getProjects();
  onMount(() => {
    projects.guiding = true;
    return () => (projects.guiding = false);
  });
  const before = untrack(() => workspace.added);
  /** ここで足したもの。まだなら、今あるもの */
  const project = $derived.by(() => {
    const now = workspace.added === before ? workspace.project : workspace.added?.project;
    return workspace.board.projects.find(({ id }) => id === now) ?? workspace.board.projects[0];
  });
  const steps = $derived([!!project, plugins.forAgents.some(({ enabled }) => enabled)]);
  let error = $state<string | null>(null);
  let going = false;

  async function choose() {
    await projects.choose();
    // 窓の下に出る失敗の知らせは、この画面の後ろに隠れる
    const failed = workspace.error;
    workspace.error = null;
    error = failed && (await attempt(() => Promise.reject(failed)));
  }
</script>

{#snippet mark(step: number)}
  <span class={['mark', { done: steps[step - 1] }]}>
    {#if steps[step - 1]}<span role="img" aria-label={t('welcome-done')}><Icon name="check" size={14} /></span>{:else}{step}{/if}
  </span>
{/snippet}

<Dialog
  title={t('welcome-title')}
  submit={t('welcome-task')}
  cancel={workspace.board.tasks.length ? t('dialog-close') : t('welcome-skip')}
  disabled={!project}
  run={async () => {
    going = true;
    return null;
  }}
  onClose={() => onClose(going ? project : null)}
>
  <ol>
    <li>
      {@render mark(1)}
      <div class="text">
        <b>{t('welcome-project')}</b>
        <p>{project?.name ?? t('welcome-project-detail')}</p>
      </div>
      <Button label={t('welcome-project-choose')} icon="folder-plus" primary={!project} disabled={projects.choosing} onclick={() => void choose()} />
    </li>
    <li>
      {@render mark(2)}
      <div class="text">
        <b>{t('welcome-agent')}</b>
        <p>{t('welcome-agent-detail')}</p>
        {#each plugins.forAgents as { id, name, icon, enabled } (id)}
          <div class="agent">
            {#if icon}<img src={icon} alt="" draggable="false" />{:else}<Icon name="plug" size={16} />{/if}
            <span>{name}</span>
            <Switch label={name} checked={enabled} onchange={async (on) => (error = await attempt(() => plugins.port.enable(id, on)))} />
          </div>
        {/each}
      </div>
    </li>
  </ol>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</Dialog>

<style>
  ol {
    display: flex;
    flex-direction: column;
    gap: var(--space-5);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    gap: var(--space-3);
    align-items: flex-start;
  }

  .mark {
    display: grid;
    flex: none;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: var(--raised);
    color: var(--muted);
    font-size: var(--text-s);
    font-weight: 600;
  }

  .done {
    background: color-mix(in srgb, var(--accent) 20%, transparent);
    color: var(--accent);
  }

  .mark > span {
    display: grid;
  }

  .text {
    flex: 1;
    min-width: 0;
  }

  b {
    font-weight: 600;
    line-height: 22px;
  }

  p {
    margin: 2px 0 0;
    overflow-wrap: anywhere;
    color: var(--muted);
    font-size: var(--text-m);
    line-height: 1.5;
  }

  .error {
    color: var(--err);
    user-select: text;
  }

  .agent {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    padding-block: var(--space-2) 0;
    color: var(--muted);
  }

  .agent > span {
    flex: 1;
    overflow: hidden;
    color: var(--fg);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  img {
    width: 16px;
    height: 16px;
  }
</style>
