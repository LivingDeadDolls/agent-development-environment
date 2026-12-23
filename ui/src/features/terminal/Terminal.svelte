<script lang="ts">
  import { onMount } from 'svelte';
  import { getTerminals, getTranslate } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import { message, type Message } from '../../domain/translate.ts';
  import type { TerminalSession, TerminalSink } from '../../ports/terminal.ts';
  import { createScreen } from './screen.ts';
  import Stopped from './Stopped.svelte';

  /** タブの中のターミナル。シェルの持ち主は端末ホストで、ここは付いて写すだけ（消えても止まらない）。focused は、キーボードの相手か。onExit は、シェルが自分で終わったとき。 */
  let { task, tab, focused, onExit }: { task: number; tab: number; focused: boolean; onExit: () => void } = $props();
  const t = getTranslate();
  const terminals = getTerminals();

  let host: HTMLDivElement;
  /** シェルが動いていない理由 */
  let stopped = $state.raw<Message | null>(null);
  /** 今の画面を片付ける */
  let close = () => {};
  /** 今の画面に、キーボードを向ける */
  let focus = () => {};

  /** 画面を作ってシェルに付ける。開き直すときも作り直す（前のシェルの、まだ描いていない出力が混ざらないように）。 */
  function open(restart: boolean) {
    close();
    stopped = null;
    let closed = false;
    let session: TerminalSession | null = null;
    /** 付くまでに打ったもの */
    const typed: [Uint8Array, boolean][] = [];
    const screen = createScreen(host, {
      label: t('terminal-input'),
      onInput: (data, reply) => (session ? session.write(data, reply) : typed.push([data, reply])),
      onResize: (size) => session?.resize(size),
    });

    focus = screen.focus;
    close = () => {
      closed = true;
      session?.detach();
      screen.dispose();
    };

    const sink: TerminalSink = {
      redraw(seen, unseen, drawn) {
        if (!closed) screen.redraw(seen, unseen, drawn);
      },
      data(bytes, drawn) {
        if (!closed) screen.data(bytes, drawn);
      },
      exit() {
        if (!closed) onExit();
      },
      lost() {
        if (!closed) stopped = message('terminal-lost');
      },
    };
    terminals.open(task, tab, screen.size(), restart, sink).then(
      (opened) => {
        if (closed) return opened.detach();
        session = opened;
        // 付くまでの間に大きさが変わっていることがある
        opened.resize(screen.size());
        typed.forEach((input) => opened.write(...input));
      },
      (e) => {
        if (!closed) stopped = toMessage(e);
      },
    );
    if (focused) screen.focus();
  }

  let mounted = true;
  let replacing = $state(false);
  /** 前のバージョンで開いたシェルを全部止めてから、開く。待つ間に、ほかのタスクに移っていることがある。 */
  async function replace() {
    replacing = true;
    try {
      await terminals.replaceHost();
      if (mounted) open(true);
    } catch (e) {
      stopped = toMessage(e);
    }
    replacing = false;
  }

  // ほかの区画を閉じた・選んだときも、使う区画に付いていく
  $effect(() => {
    if (focused) focus();
  });

  onMount(() => {
    open(false);
    return () => {
      mounted = false;
      close();
    };
  });
</script>

<div class="panel">
  {#if stopped}<Stopped reason={stopped} onReopen={() => open(true)} onReplace={replace} {replacing} />{/if}
  <div class="screen" bind:this={host}></div>
</div>

<style>
  .panel {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
    padding: var(--space-2);
    background: var(--panel);
  }

  /* 色は xterm.js の画面にも使う（screen.ts） */
  .screen {
    flex: 1;
    min-height: 0;
    background: var(--panel);
    color: var(--fg);
  }
</style>
