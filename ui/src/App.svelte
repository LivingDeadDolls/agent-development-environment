<script lang="ts">
  import { untrack } from 'svelte';
  import { provideApp, type AppContext } from './app/context.ts';
  import Icon from './components/Icon.svelte';
  import type { Translate } from './domain/translate.ts';
  import Sidebar from './features/sidebar/Sidebar.svelte';
  import Terminal from './features/terminal/Terminal.svelte';

  let props: { app: AppContext } = $props();
  // 起動のときに 1 回だけ渡され、変わらない
  const app = untrack(() => props.app);
  provideApp(app);
  const { format, workspace } = app;
  const t = format as Translate;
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
    /* ターミナルが新しい大きさに合わせ直すまでの間、はみ出した分で画面全体のスクロールバーが出ないように */
    overflow: hidden;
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
