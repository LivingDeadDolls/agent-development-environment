<script lang="ts">
  import { onMount } from 'svelte';
  import { getFormat, getTerminals, getTranslate } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import type { Message } from '../../domain/translate.ts';
  import type { TerminalSession, TerminalSink } from '../../ports/terminal.ts';
  import { createScreen } from './screen.ts';

  /** タスクのターミナル。シェルの持ち主は core で、ここは付いて写すだけ（消えても止まらない）。 */
  let { task }: { task: number } = $props();
  const t = getTranslate();
  const format = getFormat();
  const terminals = getTerminals();

  let host: HTMLDivElement;
  /** シェルが動いていない理由 */
  let stopped = $state.raw<Message | null>(null);
  /** 今の画面を片付ける */
  let close = () => {};

  /** 画面を作ってシェルに付ける。開き直すときも作り直す（前のシェルの、まだ描いていない出力が混ざらないように）。 */
  function open() {
    close();
    stopped = null;
    let closed = false;
    let session: TerminalSession | null = null;
    /** 付くまでに打ったもの */
    const typed: Uint8Array[] = [];
    const screen = createScreen(host, {
      label: t('terminal-input'),
      onInput: (data) => (session ? session.write(data) : typed.push(data)),
      onResize: (size) => session?.resize(size),
    });

    close = () => {
      closed = true;
      session?.detach();
      screen.dispose();
    };

    const sink: TerminalSink = {
      data(bytes, earlier, drawn) {
        if (!closed) screen.draw(bytes, earlier, drawn);
      },
      exit() {
        if (!closed) stopped = { key: 'terminal-exited' };
      },
    };
    terminals.open(task, screen.size(), sink).then(
      (opened) => {
        if (closed) return opened.detach();
        session = opened;
        // 付くまでの間に大きさが変わっていることがある
        opened.resize(screen.size());
        typed.forEach((data) => opened.write(data));
      },
      (e) => {
        if (!closed) stopped = toMessage(e);
      },
    );
    screen.focus();
  }

  onMount(() => {
    open();
    return () => close();
  });
</script>

<div class="panel">
  {#if stopped}
    <div class="stopped" role="status">
      <span>{format(stopped.key, stopped.args)}</span>
      <button class="button primary" onclick={open}>{t('terminal-reopen')}</button>
    </div>
  {/if}
  <div class="screen" bind:this={host}></div>
</div>

<style>
  .panel {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
    padding: 8px;
    background: var(--panel);
  }

  .stopped {
    display: flex;
    flex: none;
    gap: 8px;
    align-items: center;
    margin-block-end: 6px;
    padding: 6px 10px;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--raised);
    font-size: 12px;
  }

  .stopped span {
    flex: 1;
    overflow-wrap: anywhere;
  }

  .stopped button {
    flex: none;
    padding: 2px 8px;
  }

  /* 色は xterm.js の画面にも使う（screen.ts） */
  .screen {
    flex: 1;
    min-height: 0;
    background: var(--panel);
    color: var(--fg);
  }
</style>
