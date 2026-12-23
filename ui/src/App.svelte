<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { provideApp, type AppContext } from './app/context.ts';
  import { terminalTitle } from './app/terminal-title.ts';
  import IconButton from './components/IconButton.svelte';
  import Tooltip from './components/Tooltip.svelte';
  import type { MessageCall } from './domain/messages.gen.ts';
  import type { Translate } from './domain/translate.ts';
  import ActivityBar from './features/activity-bar/ActivityBar.svelte';
  import Sidebar from './features/sidebar/Sidebar.svelte';
  import RunningDialog from './features/tabs/RunningDialog.svelte';
  import TabArea from './features/tabs/TabArea.svelte';
  import type { TabKind } from './features/tabs/kind.ts';
  import Terminal from './features/terminal/Terminal.svelte';

  let props: { app: AppContext } = $props();
  // 起動のときに 1 回だけ渡され、変わらない
  const app = untrack(() => props.app);
  provideApp(app);
  const { format, workspace } = app;
  const t = format as Translate;
  /** タブの種類と、その中身 */
  const kinds: Record<string, TabKind> = {
    terminal: { view: Terminal, icon: 'terminal', title: (label) => terminalTitle(t, label) },
  };
  /** 動いているターミナルの一覧を出している */
  let listing = $state(false);
  /** 一覧から止めた回数 */
  let stopped = $state(0);
  /** 一覧を閉じる。キーボードは、戻った所に残す（閉じるとターミナルが取るので、サイドバーの検索欄で打っている続きが、そこに入ってしまう） */
  async function closeList() {
    const at = document.activeElement;
    listing = false;
    await tick();
    if (at instanceof HTMLElement && at.isConnected) at.focus();
  }
  onMount(() => app.host.onMenu((command) => (listing ||= command === 'terminals' && !inUse && !document.querySelector('dialog[open]'))));
  // 一覧は、描く前に 1 回だけ読む（main.ts）
  const inUse = untrack(() => workspace.error?.key === ('error-store-in-use' satisfies MessageCall[0]));
</script>

<!-- WebKit が最初から持つ右クリックメニュー（再読み込み・Web で検索・共有など）は出さない -->
<svelte:window oncontextmenu={(event) => event.preventDefault()} />

<div class="app">
  {#if !inUse}
    <ActivityBar />
    <Sidebar />
  {/if}
  <main>
    {#if workspace.task !== null}
      {#key workspace.task}
        <TabArea task={workspace.task} {kinds} changes={stopped} covered={listing} />
      {/key}
    {:else}
      <div class="title-row" data-tauri-drag-region></div>
      {#if inUse}
        <p role="alert">{t('error-store-in-use')}</p>
      {:else}
        <p>{t('terminal-none')}</p>
      {/if}
    {/if}
  </main>
</div>
<Tooltip />
{#if listing}<RunningDialog onStop={() => stopped++} onClose={closeList} />{/if}
{#if workspace.error && !inUse}
  <div class="error" role="alert">
    <span>{format(workspace.error.key, workspace.error.args)}</span>
    <IconButton icon="close" label={t('error-close')} onclick={() => (workspace.error = null)} />
  </div>
{/if}

<style>
  .app {
    display: flex;
    /* ターミナルが新しい大きさに合わせ直すまでの間、はみ出した分で画面全体のスクロールバーが出ないように。 */
    /* hidden ではなく clip: hidden だと、はみ出したタブを見える所へ送る処理（scrollIntoView）が、画面全体を横にずらす */
    overflow: clip;
    height: 100%;
    /* 中の重なり順（xterm.js の透明な canvas は z-index: 2）を、ここで閉じる。外に漏れると、下のエラーの「×」が押せない */
    isolation: isolate;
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
    font-size: var(--text-m);
  }

  .error {
    position: fixed;
    bottom: var(--space-4);
    left: 50%;
    display: flex;
    gap: var(--space-2);
    align-items: center;
    max-width: 80%;
    padding: 6px 6px 6px var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--raised);
    box-shadow: var(--shadow-float);
    color: var(--err);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
    user-select: text;
    transform: translateX(-50%);
  }
</style>
