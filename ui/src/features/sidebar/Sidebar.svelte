<script lang="ts">
  import { getTranslate, getWorkspace } from '../../app/context.ts';

  const t = getTranslate();
  const workspace = getWorkspace();
  /** タスク名を入力しているプロジェクト */
  let adding = $state<number | null>(null);
  let title = $state('');

  function toggle(project: number) {
    adding = adding === project ? null : project;
    title = '';
  }

  async function submit(event: SubmitEvent, project: number) {
    event.preventDefault();
    if (await workspace.addTask(project, title)) adding = null;
  }
</script>

<nav aria-label={t('sidebar-label')}>
  <div class="projects">
    {#each workspace.board.projects as project (project.id)}
      <section>
        <header>
          <h2 title={project.path}>{project.name}</h2>
          <button aria-label={t('task-add', { project: project.name })} aria-expanded={adding === project.id} onclick={() => toggle(project.id)}>+</button>
        </header>
        <ul>
          {#each workspace.board.tasks.filter((task) => task.project === project.id) as task (task.id)}
            <li>
              <button class="task" title={task.title} aria-current={workspace.task === task.id} onclick={() => (workspace.task = task.id)}>{task.title}</button>
            </li>
          {/each}
        </ul>
        {#if adding === project.id}
          <!-- Enter は form の送信で受ける（日本語の変換を確定する Enter では送信されない） -->
          <form onsubmit={(event) => submit(event, project.id)}>
            <input
              bind:value={title}
              aria-label={t('task-title')}
              placeholder={t('task-title')}
              autocomplete="off"
              onkeydown={(event) => event.key === 'Escape' && !event.isComposing && (adding = null)}
              {@attach (input) => input.focus()}
            />
          </form>
        {/if}
      </section>
    {:else}
      <p>{t('sidebar-empty')}</p>
    {/each}
  </div>
  <button class="add" disabled={workspace.busy} onclick={() => workspace.addProject()}>{t('project-add')}</button>
</nav>

<style>
  nav {
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-inline-end: 1px solid var(--line);
  }

  .projects {
    flex: 1;
    overflow-y: auto;
    padding: 8px;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  h2,
  .task {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  h2 {
    margin: 0;
    padding: 4px 8px;
    font-size: 12px;
    color: var(--muted);
  }

  ul {
    margin: 0 0 8px;
    padding: 0;
    list-style: none;
  }

  .task {
    width: 100%;
    text-align: start;
  }

  .task[aria-current='true'] {
    background: var(--selected);
  }

  input {
    box-sizing: border-box;
    width: 100%;
    margin-block-end: 8px;
    padding: 4px 8px;
    font: inherit;
  }

  p {
    padding: 4px 8px;
    color: var(--muted);
  }

  .add {
    margin: 8px;
    border: 1px solid var(--line);
  }
</style>
