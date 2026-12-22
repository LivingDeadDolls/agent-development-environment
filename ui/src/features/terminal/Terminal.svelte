<script lang="ts">
  import { onMount } from 'svelte';
  import { getFormat, getTerminals, getTranslate } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import type { Message } from '../../domain/translate.ts';
  import type { TerminalSession } from '../../ports/terminal.ts';
  import { createScreen } from './screen.ts';

  /** タスクのターミナル。シェルの持ち主は core で、ここは付いて写すだけ（消えても止まらない）。 */
  let { task }: { task: number } = $props();
  const t = getTranslate();
  const format = getFormat();
  const terminals = getTerminals();

  let host: HTMLDivElement;
  /** シェルが動いていない理由 */
  let stopped = $state.raw<Message | null>(null);
  let open = $state.raw(() => {});

  onMount(() => {
    const { term, dispose } = createScreen(host, t('terminal-input'));
    let session: TerminalSession | null = null;
    let disposed = false;
    // 前の出力を写している間は、その中の端末への問い合わせに xterm.js が答えた分を送らない（プロンプトに打たれてしまう）
    let replaying = false;
    term.onData((data) => {
      if (!replaying) session?.write(data);
    });
    term.onResize((size) => session?.resize(size));

    open = async () => {
      stopped = null;
      session = null;
      term.reset();
      term.focus();
      try {
        const opened = await terminals.open(task, { cols: term.cols, rows: term.rows }, {
          data(bytes, earlier) {
            if (disposed) return;
            if (earlier) replaying = true;
            term.write(bytes, () => {
              if (earlier) replaying = false;
            });
          },
          exit() {
            stopped = { key: 'terminal-exited' };
          },
        });
        if (disposed) return opened.detach();
        session = opened;
        // 開いている間に大きさが変わっていることがある
        opened.resize({ cols: term.cols, rows: term.rows });
      } catch (e) {
        stopped = toMessage(e);
      }
    };
    open();

    return () => {
      disposed = true;
      session?.detach();
      dispose();
    };
  });
</script>

{#if stopped}
  <div class="stopped" role="status">
    <span>{format(stopped.key, stopped.args)}</span>
    <button onclick={() => open()}>{t('terminal-reopen')}</button>
  </div>
{/if}
<div class="terminal"><div class="screen" bind:this={host}></div></div>

<style>
  .stopped {
    display: flex;
    gap: 8px;
    align-items: center;
    justify-content: space-between;
    padding: 4px 12px;
    border-block-end: 1px solid var(--line);
    overflow-wrap: anywhere;
  }

  .stopped button {
    flex: none;
    border: 1px solid var(--line);
  }

  /* 明るい画面でも、ターミナルは暗いまま（多くの CLI の色は暗い背景を前提にしている） */
  .terminal {
    flex: 1;
    min-height: 0;
    padding: 8px;
    color-scheme: only dark;
    background: #1e1e1e;
    color: #e6e6e6;
  }

  .screen {
    height: 100%;
  }
</style>
