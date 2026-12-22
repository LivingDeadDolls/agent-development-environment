<script lang="ts">
  import { setFormat, setTerminals, setTranslate, setWorkspace } from './app/context.ts';
  import type { Workspace } from './app/workspace.svelte.ts';
  import type { Format, Translate } from './domain/translate.ts';
  import Sidebar from './features/sidebar/Sidebar.svelte';
  import Terminal from './features/terminal/Terminal.svelte';
  import type { TerminalPort } from './ports/terminal.ts';

  let { format, workspace, terminals }: { format: Format; workspace: Workspace; terminals: TerminalPort } = $props();
  const t: Translate = (key, args?: Parameters<Format>[1]) => format(key, args);
  setFormat((...call) => format(...call));
  setTranslate(t);
  // svelte-ignore state_referenced_locally
  setWorkspace(workspace);
  // svelte-ignore state_referenced_locally
  setTerminals(terminals);
</script>

<div class="app">
  <Sidebar />
  <main>
    {#if workspace.error}
      <div class="error" role="alert">
        <span>{format(workspace.error.key, workspace.error.args)}</span>
        <button aria-label={t('error-close')} onclick={() => (workspace.error = null)}>×</button>
      </div>
    {/if}
    {#if workspace.task === null}
      <p class="empty">{t('terminal-none')}</p>
    {:else}
      {#key workspace.task}
        <Terminal task={workspace.task} />
      {/key}
    {/if}
  </main>
</div>

<style>
  .app {
    display: grid;
    grid-template-columns: 240px minmax(0, 1fr);
    height: 100vh;
  }

  main {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .error {
    display: flex;
    gap: 8px;
    align-items: start;
    justify-content: space-between;
    padding: 8px 12px;
    background: var(--danger);
    overflow-wrap: anywhere;
  }

  .empty {
    margin: auto;
    color: var(--muted);
  }
</style>
