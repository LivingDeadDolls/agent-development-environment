<script lang="ts">
  import { setFormat, setTerminals, setTranslate, setWorkspace } from './app/context.ts';
  import type { Workspace } from './app/workspace.svelte.ts';
  import Icon from './components/Icon.svelte';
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
    <div class="title-row" data-tauri-drag-region></div>
    {#if workspace.task === null}
      <p>{t('terminal-none')}</p>
    {:else}
      {#key workspace.task}
        <Terminal task={workspace.task} />
      {/key}
    {/if}
  </main>
</div>
{#if workspace.error}
  <div class="error" role="alert">
    <span>{format(workspace.error.key, workspace.error.args)}</span>
    <button class="icon-button" aria-label={t('error-close')} onclick={() => (workspace.error = null)}><Icon name="close" size={14} /></button>
  </div>
{/if}

<style>
  .app {
    display: flex;
    height: 100%;
  }

  main {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  p {
    display: grid;
    flex: 1;
    place-items: center;
    margin: 0;
    background: var(--panel);
    color: var(--muted);
    font-size: 12px;
  }

  .error {
    position: fixed;
    bottom: 16px;
    left: 50%;
    display: flex;
    gap: 8px;
    align-items: center;
    max-width: 80%;
    padding: 6px 6px 6px 12px;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--raised);
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.25);
    color: var(--err);
    font-size: 12px;
    overflow-wrap: anywhere;
    transform: translateX(-50%);
  }
</style>
