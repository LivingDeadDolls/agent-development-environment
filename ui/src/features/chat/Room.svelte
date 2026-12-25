<script module lang="ts">
  import type { Numbered } from '../../domain/chat.ts';
  /** 中を見ているサブエージェント（会話ごと）。ほかのタブへ移って戻っても、同じ所を見られるように */
  const opened = new Map<number, Numbered[]>();
</script>

<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { Chat } from '../../app/chat.svelte.ts';
  import { getChanges, getChats, getFormat, getHost, getOpenLink, getPlugins, getSearches, getSettings, getTranslate } from '../../app/context.ts';
  import { elementAt } from '../../app/element-at.ts';
  import IconButton from '../../components/IconButton.svelte';
  import type { Worked } from '../../domain/chat.ts';
  import { targetOf } from '../../domain/links.ts';
  import { message } from '../../domain/translate.ts';
  import Ask from './Ask.svelte';
  import BackgroundList from './BackgroundList.svelte';
  import Composer from './Composer.svelte';
  import Find from './Find.svelte';
  import NextAgent from './NextAgent.svelte';
  import Now from './Now.svelte';
  import OriginBar from './OriginBar.svelte';
  import Place from './Place.svelte';
  import ProblemCard from './ProblemCard.svelte';
  import Queue from './Queue.svelte';
  import QuotaCard from './QuotaCard.svelte';
  import RewindDialog from './RewindDialog.svelte';
  import { provideRoom, RoomState } from './room.svelte.ts';
  import RoomOverlay from './RoomOverlay.svelte';
  import SecretCard from './SecretCard.svelte';
  import SubagentList from './SubagentList.svelte';
  import SubagentView from './SubagentView.svelte';
  import Timeline from './Timeline.svelte';
  import TimelineMenu from './TimelineMenu.svelte';
  import type { FileFinder } from './suggestions.svelte.ts';
  import Welcome from './Welcome.svelte';

  /** 1 つの会話。上から、やり取り・答えを待っているもの・入力欄。 */
  interface Props {
    id: number;
    /** 相手のプラグイン */
    agent: string;
    task: number;
    pane: number;
    /** キーボードの相手か */
    focused: boolean;
    /** 見せる会話を変える。`{ chat }` なら、その会話。`{ agent }` なら、その相手との新しい会話 */
    onData: (data: unknown) => Promise<void>;
  }
  let { id, agent, task, pane, focused, onData }: Props = $props();
  const t = getTranslate();
  const format = getFormat();
  const plugins = getPlugins();
  const open = getOpenLink();
  const settings = getSettings();
  const host = getHost();
  const chat = untrack(() => new Chat(id, getChats()));
  const view = $derived(chat.view);
  const room = provideRoom(new RoomState(untrack(() => task)));
  /** 途中で替わることがある */
  const talking = $derived(view?.agent ?? agent);
  /** 相手の表示名 */
  const name = $derived(plugins.all.find((plugin) => plugin.id === talking)?.name ?? talking);
  /** まだ何も話していない */
  const fresh = $derived(!!view && !view.title && !view.queue.length && !chat.entries.some(({ item }) => item.type === 'user'));

  onMount(() => chat.open());
  let finding = $state(false);
  let find = $state<Find>();
  function endFind() {
    finding = false;
    composer?.focus();
  }
  /** ファイルを、この会話の上までドラッグしてきた */
  let dragging = $state(false);
  onMount(() => {
    // ダイアログを出している間は、ダイアログの上
    const here = (x: number, y: number) => root.contains(elementAt(settings, x, y));
    const stops = [
      host.onMenu((command) => {
        if (command !== 'find' || !focused || !timeline || document.querySelector('dialog[open]')) return;
        if (finding) find?.focus();
        else finding = true;
      }),
      host.onDrag((at) => (dragging = !!at && here(at.x, at.y))),
      host.onDrop((paths, x, y) => {
        dragging = false;
        // ファイルでないもの（文字やリンク）を落としたときも、パスが空で届く
        if (!paths.length || !here(x, y)) return;
        composer?.focus();
        void chat.draft.addFiles(paths);
      }),
    ];
    return () => stops.forEach((stop) => stop());
  });
  /** ⌘S は、書きかけを取っておく */
  onMount(() => host.onMenu((command) => focused && command === 'file-save' && !document.querySelector('dialog[open]') && composer?.shelve()));
  /** 失敗は、渡した先が画面に出す */
  const show = (data: object) => void onData(data).catch(() => {});
  // 新しい会話では、送る前にモデルなどを選べるように、開いたらすぐにエージェントを動かす。続きは、送ったときに動かす
  let woken = false;
  $effect(() => {
    if (woken || !view) return;
    woken = true;
    if (fresh && view.phase === 'idle' && !view.problem) void chat.wake();
  });

  let root: HTMLDivElement;
  let composer = $state<Composer>();
  let timeline = $state<Timeline>();
  let queue = $state<Queue>();
  // もうこの中にあるなら奪わない（質問の欄を押して、このペインを選んだとき）
  $effect(() => {
    if (focused && composer && !root.contains(document.activeElement)) composer.focus();
  });
  // 確認に答えると消えるボタンなどを押した後は、フォーカスがどこにも無い。入力欄に戻す
  $effect(() => {
    void view;
    if (focused && composer && document.activeElement === document.body) composer.focus();
  });

  const changes = getChanges();
  /** 1 往復で変わったものを、差分のタブで見せる */
  const showWork = ({ from, to }: Worked) => void changes.of(task).show({ kind: 'trees', from, to: to.tree }, null);
  /** 戻してよいか確かめている所。undefined なら、出していない */
  let rewinding = $state<number | null>();
  /** 戻した指示は、直して送れるように、core が入力欄に足す */
  function moved(left: string[]) {
    if (left.length) chat.error = message('chat-rewind-left', { files: left.join(', ') });
  }

  /** 中を見ているサブエージェント。その中のものを開くと、後ろに足す。空なら、会話そのもの */
  let path = $state.raw(untrack(() => opened.get(id) ?? []));
  function look(next: Numbered[]) {
    path = next;
    finding = false;
    opened.set(id, next);
  }
  const inside = $derived(path.at(-1));

  /** 空の入力欄で ⌥↑ を押すと、最後に待たせた指示を直す */
  function onkeydown(event: KeyboardEvent) {
    if (!queue || !event.altKey || event.key !== 'ArrowUp' || !(event.target instanceof HTMLTextAreaElement) || event.target.value) return;
    event.preventDefault();
    queue.editLast();
  }

  const { port: files } = getSearches();
  const finder: FileFinder = {
    async find(query, fresh) {
      const { found, more } = await files.names(task, query, fresh);
      return { paths: found.map(({ text }) => text), more };
    },
    close: () => files.closeNames(),
  };

  /** ターミナルのリンクと同じ決まりで開く（http・https と、本当にあるファイルだけ。実行されうるものは開かない） */
  function openLink(href: string) {
    const { target, at } = targetOf(href);
    void open(task, pane, target, at);
  }
</script>

<!-- ダイアログを出している間に使うペインが替わると、閉じたときに、フォーカスの戻る所が無い -->
<svelte:document onclosecapture={({ target }) => focused && ((target as Node).contains(document.activeElement) || document.activeElement === document.body) && composer?.focus()} />

<!-- 中のボタンやリンクを押しても、入力欄からキーボードを奪わない（WebKit は、ボタンを押すとフォーカスを外す） -->
<div class="room" bind:this={root} role="presentation" {onkeydown} onpointerdowncapture={(event) => (event.target as Element).closest('button, a') && event.preventDefault()}>
  {#if view}
    {#if view.origin !== null && !inside}<OriginBar {chat} {view} origin={view.origin} />{/if}
    {#if inside}
      {#key inside.number}<SubagentView {chat} one={inside} {focused} {openLink} onOpen={(one) => look([...path, one])} onBack={() => look(path.slice(0, -1))} />{/key}
    {:else if fresh}
      <Welcome {task} {name} current={id} onOpen={(old) => show({ chat: old })} />
    {:else}
      {#if finding && timeline}<Find bind:this={find} {chat} {timeline} onClose={endFind} />{/if}
      <TimelineMenu {chat} {openLink}><Timeline bind:this={timeline} {chat} {openLink} onOpen={(one) => look([one])} onWork={showWork} onRewind={(number) => (rewinding = number)} /></TimelineMenu>
    {/if}
    <div class="dock">
      {#if !inside}<Now {chat} {view} />{/if}
      {#if !inside && view.subagents.length}<SubagentList {chat} {view} onOpen={(one) => look([one])} />{/if}
      {#if chat.background.length && !inside}<BackgroundList entries={chat.background} />{/if}
      {#if view.quota && !inside && chat.resting}<QuotaCard {chat} quota={view.quota} />{/if}
      {#if view.next && !inside}<NextAgent {chat} {view} agent={view.next} />{/if}
      {#if view.problem && !inside}<ProblemCard {chat} problem={view.problem} {name} />{/if}
      {#if view.asks.length}{#key view.asks[0]}<Ask {chat} number={view.asks[0]!} {openLink} />{/key}{/if}
      {#if view.secrets.length}{#key view.secrets[0]!.id}<SecretCard {chat} ask={view.secrets[0]!} />{/key}{/if}
      {#if view.queue.length && !inside}<Queue bind:this={queue} {chat} {view} onLeave={() => composer?.focus()} />{/if}
      {#if chat.error}
        <div class="error" role="alert">
          <span>{format(chat.error.key, chat.error.args)}</span>
          <IconButton icon="close" size={12} label={t('error-close')} onclick={() => (chat.error = null)} />
        </div>
      {/if}
      <!-- サブエージェントには、親だけが頼める -->
      {#if !inside}<Composer bind:this={composer} {chat} {task} {view} agent={talking} {finder} {dragging} agents={fresh ? plugins.agents : []} onAgent={(agent) => (view.born !== 'fork' ? void chat.switchAgent(agent) : show({ agent }))} onSend={() => timeline?.toEnd()} /><Place {task} phase={view.phase} />{/if}
    </div>
  {:else if chat.error}
    <p role="alert">{format(chat.error.key, chat.error.args)}</p>
  {/if}
</div>
<RoomOverlay {room} />
{#if rewinding !== undefined}<RewindDialog {chat} number={rewinding} onMoved={moved} onClose={() => (rewinding = undefined)} />{/if}

<style>
  .room {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
    font-size: var(--text-l);
  }

  /* やり取りと、幅をそろえる */
  .dock {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: var(--space-2);
    box-sizing: border-box;
    width: 100%;
    max-width: 800px;
    max-height: 100%;
    margin-inline: auto;
    padding: 0 var(--space-4) var(--space-3);
  }

  .error {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    color: var(--err);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
    user-select: text;
  }

  .error span {
    flex: 1;
    overflow-y: auto;
    max-height: 20vh;
    white-space: pre-wrap;
  }

  p {
    display: grid;
    flex: 1;
    place-items: center;
    margin: 0;
    padding: var(--space-4);
    color: var(--muted);
    font-size: var(--text-m);
  }
</style>
