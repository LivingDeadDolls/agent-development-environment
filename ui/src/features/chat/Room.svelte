<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { Chat } from '../../app/chat.svelte.ts';
  import { getChats, getFormat, getHost, getPlugins, getSearches, getSettings, getTerminals, getTranslate, getWorkspace } from '../../app/context.ts';
  import { elementAt } from '../../app/element-at.ts';
  import { toMessage } from '../../app/to-message.ts';
  import IconButton from '../../components/IconButton.svelte';
  import { targetOf } from '../../domain/links.ts';
  import Ask from './Ask.svelte';
  import Composer from './Composer.svelte';
  import Now from './Now.svelte';
  import ProblemCard from './ProblemCard.svelte';
  import SecretCard from './SecretCard.svelte';
  import Timeline from './Timeline.svelte';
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
  const workspace = getWorkspace();
  const terminals = getTerminals();
  const settings = getSettings();
  const host = getHost();
  const chat = untrack(() => new Chat(id, getChats()));
  const view = $derived(chat.view);
  /** 相手の表示名 */
  const name = $derived(plugins.all.find((plugin) => plugin.id === agent)?.name ?? agent);
  /** まだ何も話していない */
  const fresh = $derived(!!view && !view.title && !view.queue.length && !chat.entries.some(({ item }) => item.type === 'user'));

  onMount(() => chat.open());
  /** ファイルを、この会話の上までドラッグしてきた */
  let dragging = $state(false);
  onMount(() => {
    // ダイアログを出している間は、ダイアログの上
    const here = (x: number, y: number) => root.contains(elementAt(settings, x, y));
    const stops = [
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
  // もうこの中にあるなら奪わない（質問の欄を押して、このペインを選んだとき）
  $effect(() => {
    if (focused && composer && !root.contains(document.activeElement)) composer.focus();
  });
  // 確認に答えると消えるボタンなどを押した後は、フォーカスがどこにも無い。入力欄に戻す
  $effect(() => {
    void view;
    if (focused && composer && document.activeElement === document.body) composer.focus();
  });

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
    void terminals.openLink(task, pane, target, at).catch((e) => (workspace.error = toMessage(e)));
  }
</script>

<!-- ダイアログを出している間に使うペインが替わると、閉じたときに、フォーカスの戻る所が無い -->
<svelte:document onclosecapture={({ target }) => focused && ((target as Node).contains(document.activeElement) || document.activeElement === document.body) && composer?.focus()} />

<!-- 中のボタンやリンクを押しても、入力欄からキーボードを奪わない（WebKit は、ボタンを押すとフォーカスを外す） -->
<div class="room" bind:this={root} role="presentation" onpointerdowncapture={(event) => (event.target as Element).closest('button, a') && event.preventDefault()}>
  {#if view}
    {#if fresh}
      <Welcome {task} {name} current={id} onOpen={(old) => show({ chat: old })} />
    {:else}
      <Timeline bind:this={timeline} {chat} {openLink} />
    {/if}
    <div class="dock">
      <Now {chat} {view} />
      {#if view.problem}<ProblemCard {chat} problem={view.problem} {name} />{/if}
      {#if view.asks.length}{#key view.asks[0]}<Ask {chat} number={view.asks[0]!} {openLink} />{/key}{/if}
      {#if view.secrets.length}{#key view.secrets[0]!.id}<SecretCard {chat} ask={view.secrets[0]!} />{/key}{/if}
      {#if view.queue.length}
        <ul>
          {#each view.queue as { id, text, attachments } (id)}<li><span>{text || attachments.map(({ name }) => name).join(', ')}</span><small>{t('chat-queue')}</small></li>{/each}
        </ul>
      {/if}
      {#if chat.error}
        <div class="error" role="alert">
          <span>{format(chat.error.key, chat.error.args)}</span>
          <IconButton icon="close" size={12} label={t('error-close')} onclick={() => (chat.error = null)} />
        </div>
      {/if}
      <Composer bind:this={composer} {chat} {task} {view} {agent} {finder} {dragging} agents={fresh ? plugins.agents : []} onAgent={(agent) => show({ agent })} onSend={() => timeline?.toEnd()} />
    </div>
  {:else if chat.error}
    <p role="alert">{format(chat.error.key, chat.error.args)}</p>
  {/if}
</div>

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

  ul {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 2px;
    overflow-y: auto;
    max-height: 20vh;
    margin: 0;
    padding: var(--space-2) var(--space-3);
    border: 1px dashed var(--line);
    border-radius: var(--radius-l);
    color: var(--muted);
    font-size: var(--text-m);
    list-style: none;
  }

  li {
    display: flex;
    gap: var(--space-3);
    align-items: baseline;
    justify-content: space-between;
  }

  li span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  small {
    flex: none;
    font-size: var(--text-s);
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
