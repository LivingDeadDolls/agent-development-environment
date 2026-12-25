<script module lang="ts">
  /** 打ちかけの文（会話ごと）。ほかのタブへ移ると中身は消えるので、戻ったときに続きを打てるように */
  const drafts = new Map<number, string>();
  /** 相手を替えると、別の会話になる。打ちかけの文は、そこへ持っていく */
  let carried = '';
</script>

<script lang="ts">
  import { untrack } from 'svelte';
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getSettings, getTranslate } from '../../app/context.ts';
  import ChoiceButton from '../../components/ChoiceButton.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import type { MenuItem } from '../../components/MenuList.svelte';
  import TextArea from '../../components/TextArea.svelte';
  import { isOver, type Choice, type View } from '../../domain/chat.ts';
  import type { Plugin } from '../../domain/plugin.ts';
  import ChatMenu from './ChatMenu.svelte';
  import ContextButton from './ContextButton.svelte';

  /** 入力欄。下に、エージェントが選ばせるもの（モデル、権限モードなど）を並べる。agents は、まだ替えられる相手の一覧。 */
  interface Props {
    chat: Chat;
    view: View;
    agent: string;
    agents: Pick<Plugin, 'id' | 'name' | 'icon'>[];
    onAgent: (agent: string) => void;
    onSend: () => void;
  }
  let { chat, view, agent, agents, onAgent, onSend }: Props = $props();
  const t = getTranslate();
  const settings = getSettings();
  let text = $state(untrack(() => drafts.get(chat.id) ?? (view.title ? '' : carried)));
  carried = '';
  let area: TextArea;
  export const focus = () => area.focus();

  /** 往復が終わった後に、エージェントが自分で続けている作業。見るのは、最後のほうだけ */
  const going = $derived(view.phase === 'ready' && chat.entries.slice(-20).some(({ item }) => item.type === 'tool' && !isOver(item.progress)));
  const working = $derived(view.phase === 'working' || view.phase === 'stopping' || (view.phase === 'starting' && view.queue.length > 0) || going);

  /** 打っている途中に確認が届いたか。そのまま送ったら、断ることにはせずに、順番を待たせる */
  let ahead = $state(false);
  const ask = $derived(view.asks.length && chat.item(view.asks[0]!)?.type === 'permission' ? view.asks[0]! : null);
  $effect(() => {
    void ask;
    ahead = untrack(() => !!text.trim());
  });
  $effect(() => {
    if (!text.trim()) ahead = false;
  });
  /** 許可の確認を待っている間に書き始めた文は、断る代わりの指示になる */
  const asked = $derived(ahead ? null : ask);
  /** 作業の途中で、すぐに渡せる */
  const steers = $derived(view.phase === 'working' && view.can.steer && ask === null);
  const steersFirst = $derived(steers && settings.config.chat.follow_up === 'steer');
  const label = $derived(asked !== null ? t('chat-send-instead') : steersFirst ? t('chat-send-now') : working ? t('chat-send-later') : t('chat-send'));

  function keep(now: string) {
    text = now;
    if (now) drafts.set(chat.id, now);
    else drafts.delete(chat.id);
  }
  // 打つたびに覚える（欄は、値を直に変える）
  $effect(() => keep(text));

  /** other は、作業の途中での渡し方を、設定とは逆にする */
  async function send(other = false) {
    const sent = text;
    if (!sent.trim()) return;
    keep('');
    onSend();
    // 送れなかったら、打ったものを戻す。待つ間に打った続きは、後ろに残す
    const done = asked !== null ? chat.sendInstead(asked, sent) : steers && steersFirst !== other ? chat.sendNow(sent) : chat.send(sent);
    if (!(await done)) keep([sent, text].filter(Boolean).join('\n'));
  }

  /** 止める。送っていなかった指示は、入力欄に戻す */
  async function stop() {
    const waiting = await chat.stop();
    if (waiting.length) keep([...waiting, text].filter(Boolean).join('\n\n'));
  }

  function change(id: string) {
    carried = text;
    onAgent(id);
  }

  function onkeydown(event: KeyboardEvent) {
    // 日本語の変換を確定する Enter や、やめる Escape では動かさない（WebKit では、isComposing が先に false になり、keyCode の 229 だけが残る）。
    // 押し続けた Escape も同じ（検索欄を閉じた続きが、ここに届く）
    if (event.isComposing || event.keyCode === 229) return;
    if (event.key === 'Enter' && !event.shiftKey && !event.altKey) {
      event.preventDefault();
      void send(event.metaKey);
    } else if (event.key === 'Escape' && working && !text && !event.repeat) {
      event.preventDefault();
      void stop();
    }
  }

  const items = ({ id, value, picks }: Choice): MenuItem[] =>
    picks.map((pick) => ({ label: pick.name, detail: pick.detail && pick.detail !== pick.name ? pick.detail : undefined, selected: pick.value === value, onclick: () => void chat.choose(id, pick.value) }));
  const now = ({ value, picks }: Choice) => picks.find((pick) => pick.value === value)?.name ?? String(value);
  const others = $derived(agents.map(({ id, name, icon }): MenuItem => ({ label: name, icon: icon ? { image: icon } : 'chat', selected: id === agent, onclick: () => id !== agent && change(id) })));
  const own = $derived(agents.find(({ id }) => id === agent));
</script>

<div class="composer">
  <div class="text">
    <TextArea bind:this={area} label={t('chat-input')} placeholder={asked !== null ? t('chat-instead-example') : t('chat-input-example')} bind:value={text} {onkeydown} />
  </div>
  <div class="tools">
    <div class="options">
      {#if agents.length > 1 && own}<ChoiceButton label={t('chat-agent')} value={own.name} image={own.icon} items={others} />{/if}
      {#each view.options as option (option.id)}
        {#if typeof option.value === 'boolean'}
          <button type="button" class="switch" tabindex="0" aria-pressed={option.value} data-tooltip={option.detail || undefined} onclick={() => chat.choose(option.id, !option.value)}>{option.name}</button>
        {:else if option.picks.length}
          <ChoiceButton label={option.name || t('chat-mode')} value={now(option)} items={items(option)} />
        {/if}
      {/each}
    </div>
    <!-- 失敗した後などに残った指示も、取り消せるように -->
    {#if working || view.queue.length}<IconButton icon="square" size={16} label={view.phase === 'stopping' ? t('chat-stop-force') : working ? t('chat-stop') : t('chat-queue-back')} onclick={stop} />{/if}
    {#if view.usage}<ContextButton {chat} usage={view.usage} compactable={view.can.compact && !working && !view.queue.length} />{/if}
    {#if view.title}<ChatMenu {chat} {view} {working} />{/if}
    <IconButton icon="arrow-up" size={16} {label} disabled={!text.trim()} onclick={() => send()} />
  </div>
</div>

<style>
  .composer {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-3) var(--space-3) var(--space-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-xl);
    background: var(--bg);
  }

  .composer:focus-within {
    border-color: var(--focus);
  }

  .text {
    overflow-y: auto;
    max-height: 35vh;
  }

  .tools,
  .options {
    display: flex;
    gap: var(--space-1);
    align-items: center;
  }

  .options {
    flex: 1;
    flex-wrap: wrap;
    min-width: 0;
    margin-inline-start: calc(-1 * var(--space-2));
  }

  .tools {
    align-items: flex-end;
  }

  .switch {
    height: 24px;
    padding-inline: var(--space-2);
    border-radius: var(--radius-s);
    color: var(--muted);
    font-size: var(--text-s);
  }

  .switch:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }

  .switch:hover {
    background: var(--raised);
    color: var(--fg);
  }

  .switch[aria-pressed='true'] {
    color: var(--done);
    font-weight: 600;
  }
</style>
