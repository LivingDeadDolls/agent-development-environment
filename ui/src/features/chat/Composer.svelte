<script lang="ts">
  import { untrack } from 'svelte';
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getHost, getSettings, getTranslate, getWorkspace } from '../../app/context.ts';
  import ChoiceButton from '../../components/ChoiceButton.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import Menu from '../../components/Menu.svelte';
  import type { MenuItem } from '../../components/MenuList.svelte';
  import SuggestList from '../../components/SuggestList.svelte';
  import TextArea from '../../components/TextArea.svelte';
  import type { Choice, View } from '../../domain/chat.ts';
  import type { Plugin } from '../../domain/plugin.ts';
  import { guard } from '../../domain/secret.ts';
  import { nextLine, piecesOf } from '../../domain/writing.ts';
  import Attachments from './Attachments.svelte';
  import ChatMenu from './ChatMenu.svelte';
  import ContextButton from './ContextButton.svelte';
  import ManyDialog from './ManyDialog.svelte';
  import { Recall } from './recall.ts';
  import SecretDialog from './SecretDialog.svelte';
  import { Suggestions, type FileFinder, type Suggestion } from './suggestions.svelte.ts';

  /** 入力欄。上に付けたもの、下に、エージェントが選ばせるもの（モデル、権限モードなど）を並べる。agents は、まだ替えられる相手の一覧。 */
  interface Props {
    chat: Chat;
    task: number;
    view: View;
    agent: string;
    agents: Pick<Plugin, 'id' | 'name' | 'icon'>[];
    finder: FileFinder;
    /** ファイルを、この会話の上までドラッグしてきた */
    dragging: boolean;
    onAgent: (agent: string) => void;
    onSend: () => void;
  }
  let { chat, task, view, agent, agents, finder, dragging, onAgent, onSend }: Props = $props();
  const t = getTranslate();
  const host = getHost();
  const settings = getSettings();
  const workspace = getWorkspace();
  const id = $props.id();
  // 会話が替わると、この部品ごと作り直す（Chat.svelte）
  // svelte-ignore state_referenced_locally
  const { draft, port } = chat;
  let root = $state<HTMLDivElement>();
  let area: TextArea;
  export const focus = () => area.focus();

  /** `@` で指せる、このタスクのほかの会話 */
  const others = async () => (await port.list(task)).filter((one) => one.chat !== chat.id && one.title && one.updated > 0);
  // svelte-ignore state_referenced_locally
  const suggestions = new Suggestions(() => draft.commands, finder, others);
  const recall = new Recall((before) => port.sent(chat.id, before));
  const suggested = $derived(suggestions.rows.length > 0);

  // 画面で打っても、外から足しても、落ち着いたら書き留める
  $effect(() => {
    void draft.text;
    draft.touch();
  });
  // `/` を打った後に届いたら、出し直す
  $effect(() => {
    void draft.commands;
    untrack(() => suggestions.refresh());
  });

  /** 往復が終わった後に、エージェントが自分で続けている作業 */
  const going = $derived(chat.background.length > 0 || (view.phase === 'ready' && view.subagents.length > 0));
  const working = $derived(view.phase === 'working' || view.phase === 'stopping' || (view.phase === 'starting' && view.queue.length > 0) || going);

  /** 画像を受け取れない相手に、画像を付けている */
  const refused = $derived(view.takes?.images === false && view.attachments.some(({ type }) => type === 'image'));
  const written = $derived(!!draft.text.trim() || view.attachments.length > 0);
  const ready = $derived(!refused && (!!draft.text.trim() || (!draft.sending && (view.attachments.length > 0 || draft.adding > 0))));

  /** 打っている途中に確認が届いたか。そのまま送ったら、断ることにはせずに、順番を待たせる */
  let ahead = $state(false);
  const ask = $derived(view.asks.length && chat.item(view.asks[0]!)?.type === 'permission' ? view.asks[0]! : null);
  $effect(() => {
    void ask;
    ahead = untrack(() => !!draft.text.trim());
  });
  $effect(() => {
    if (!draft.text.trim()) ahead = false;
  });
  /** 許可の確認を待っている間に書き始めた文は、断る代わりの指示になる */
  const asked = $derived(ahead ? null : ask);
  /** 作業の途中で、すぐに渡せる */
  const steers = $derived(view.phase === 'working' && view.can.steer && ask === null);
  const steersFirst = $derived(steers && settings.config.chat.follow_up === 'steer');
  const label = $derived(asked !== null ? t('chat-send-instead') : steersFirst ? t('chat-send-now') : working && !going ? t('chat-send-later') : t('chat-send'));

  /** 消した候補。次のものが届くまで、出さない */
  let dismissed = $state('');
  /** 作業が終わった後の、空の欄に薄く出す、次の指示の候補 */
  const suggestion = $derived(!settings.config.chat.suggest || working || written || view.queue.length || view.asks.length || view.suggestion === dismissed ? '' : view.suggestion);

  /** 書きかけを、付けたものごと取っておく。空なら、最後に取っておいたものを戻す */
  export function shelve() {
    if (written || draft.adding) void draft.shelve();
    else if (view.shelf.length) void draft.unshelve(view.shelf.length - 1);
  }

  /** このプロジェクトで worktree を作れるか */
  let splits = $state(false);
  let many = $state(false);
  $effect(() => {
    const project = workspace.board.tasks.find(({ id }) => id === task)?.project;
    if (agents.length > 1 && project !== undefined) void workspace.canHaveWorktrees(project).then((can) => (splits = can));
  });

  /** other は、作業の途中での渡し方を、設定とは逆にする。next なら、送った後に、同じ設定の新しい会話に移る */
  async function send(other = false, next = false) {
    if (!ready) return;
    const way = asked !== null ? { instead: asked } : { now: steers && steersFirst !== other };
    suggestions.close();
    recall.reset();
    guarded = [];
    onSend();
    if ((await chat.send(way)) && next) await chat.again();
  }

  /** 止める。送っていなかった指示は、入力欄に戻す */
  async function stop() {
    const waiting = await chat.stop();
    if (waiting.length) draft.text = [...waiting, draft.text].filter(Boolean).join('\n\n');
  }

  /** 相手を替える。別の会話になることもあり、書きかけは core がそこへ移すので、先に全部を届ける */
  async function change(id: string) {
    await draft.settle();
    onAgent(id);
  }

  function look(text: string) {
    // コマンドは、エージェントが動いていないと分からない
    if (suggestions.look(text, area.caret()) && !draft.commands.length && view.phase === 'idle' && !view.problem) void chat.wake();
  }

  function pick(row: Suggestion) {
    const place = suggestions.pick(row);
    if (!place) return;
    if (row.chat) {
      area.replace(place.from, place.to, '');
      return void draft.quote({ source: 'reply', name: row.label, text: t('chat-mention-text', { title: row.label, chat: String(row.chat) }) });
    }
    const spaced = row.deeper || draft.text[place.to] === ' ';
    area.replace(place.from, place.to, spaced ? place.text : `${place.text} `);
  }

  async function older(up: boolean) {
    const text = await recall.step(up).catch(() => null);
    if (text === null) return;
    area.replace(0, draft.text.length, text);
    // 前の指示が / で始まっていても、候補は出さない
    suggestions.close();
  }

  /** 改行する。箇条書きや番号の途中なら、続ける */
  function breakLine(caret: number) {
    const { insert, erase } = nextLine(draft.text, caret);
    area.replace(caret - erase, caret, insert);
  }

  /** 矢印で、前後の指示に移るか。呼び出した指示が何行もあれば、端に着くまでは、その中を動く */
  function leaves(up: boolean): boolean {
    const { text } = draft;
    return (up && !text) || (recall.shows(text) && (area.isOneLine() || area.caret() === (up ? 0 : text.length)));
  }

  function onkeydown(event: KeyboardEvent) {
    // 日本語の変換を確定する Enter や、やめる Escape、変換の候補を選ぶ矢印では動かさない
    // （WebKit では、isComposing が先に false になり、keyCode の 229 だけが残る）
    if (event.isComposing || event.keyCode === 229) return;
    const { key } = event;
    const plain = !event.shiftKey && !event.altKey && !event.metaKey && !event.ctrlKey;
    const step = plain ? { ArrowDown: 1, ArrowUp: -1 }[key] : undefined;
    if (suggestion && plain && (key === 'Tab' || key === 'ArrowRight')) area.insert(suggestion);
    else if (suggestion && key === 'Escape') dismissed = suggestion;
    else if (suggested && step) suggestions.move(step);
    else if (suggested && key === 'Escape') suggestions.dismiss();
    // もう全部打ってあれば、Enter は送る
    else if (suggested && (key === 'Tab' || (key === 'Enter' && !suggestions.isTyped(draft.text)))) pick(suggestions.rows[suggestions.at]!);
    else if (key === 'Enter' && !event.shiftKey && !event.altKey) void send(event.metaKey);
    else if (key === 'Enter' && !event.shiftKey && event.metaKey) void send(false, true);
    else if (key === 'Enter' && event.shiftKey && !event.altKey && !event.metaKey && area.caret() !== null) breakLine(area.caret()!);
    // 押し続けたものは、検索欄などを閉じた続き
    else if (key === 'Escape' && working && !draft.text && !event.repeat) void stop();
    else if (step && leaves(step < 0)) void older(step < 0);
    else if (key.toLowerCase() === 'v' && event.metaKey && event.shiftKey) {
      asIs = true;
      host.paste();
    }
    else return;
    event.preventDefault();
  }

  /** これより長い貼り付けは、付ける文にする。入力欄が埋まって、書いた指示が見えなくなるため */
  const LONG = { letters: 10_000, lines: 200 };
  /** ⌘⇧V で貼り付けている。鍵も長い文も、そのまま入れる */
  let asIs = false;
  /** 貼り付けた文の中にあり、秘密の値として付けた鍵の名前 */
  let guarded = $state.raw<string[]>([]);
  let secret = $state(false);

  function pasteText(text: string, raw: boolean) {
    if (raw) return area.insert(text);
    const secrets = view.attachments.filter((one) => one.type === 'excerpt' && one.source === 'secret').length;
    const { text: safe, found } = guard(text, secrets + 1);
    const lines = safe.split('\n').length;
    const long = safe.length > LONG.letters || lines > LONG.lines;
    for (const { name, value } of found) void draft.addSecret(name, value);
    if (found.length) guarded = found.map(({ name }) => name);
    if (long) void draft.quote({ source: 'text', name: t('chat-pasted', { count: lines }), text: safe });
    else area.insert(safe);
  }

  async function onpaste(event: ClipboardEvent) {
    const { clipboardData: data } = event;
    const raw = asIs;
    asIs = false;
    // 読めるのは、この出来事の間だけ
    const text = data?.getData('text/plain').replace(/\r\n?/g, '\n');
    const images = [...(data?.files ?? [])].filter(({ type }) => type.startsWith('image/'));
    event.preventDefault();
    // Finder でコピーしたファイルは、WebKit からは場所が分からず、空のファイルなら名前の文字として届く
    const paths = await host.pastedFiles().catch(() => []);
    if (paths.length) void draft.addFiles(paths);
    // 表計算ソフトなどは、文字と一緒に画像も入れる。文字があれば、文字を貼り付ける
    else if (text) pasteText(text, raw);
    else images.forEach(draft.addImage);
  }

  const items = ({ id, value, picks }: Choice): MenuItem[] =>
    picks.map((pick) => ({ label: pick.name, detail: pick.detail && pick.detail !== pick.name ? pick.detail : undefined, selected: pick.value === value, onclick: () => void chat.choose(id, pick.value) }));
  const now = ({ value, picks }: Choice) => picks.find((pick) => pick.value === value)?.name ?? String(value);
  const agentItems = $derived<MenuItem[]>([
    ...agents.map(({ id, name, icon }): MenuItem => ({ label: name, icon: icon ? { image: icon } : 'chat', selected: id === agent, onclick: () => id !== agent && void change(id) })),
    ...(splits && ready ? [{ label: t('chat-many'), lined: true, onclick: () => (many = true) }] : []),
  ]);
  const shelf = $derived(view.shelf.map((label, at): MenuItem => ({ label, onclick: () => void draft.unshelve(at) })).reverse());
  const own = $derived(agents.find(({ id }) => id === agent));
</script>

<div class={['composer', { dragging }]} bind:this={root}>
  {#if view.attachments.length || draft.adding}
    <div class="attached"><Attachments {chat} items={view.attachments} busy={draft.adding > 0} onRemove={(id) => void chat.detach(id)} /></div>
  {/if}
  {#if guarded.length}<p class="note" role="status">{t('chat-secret-guarded', { names: guarded.join(', ') })}</p>{/if}
  {#if refused}<p role="alert">{t('error-chat-no-images')}</p>{/if}
  <div class="text">
    <TextArea
      bind:this={area}
      label={t('chat-input')}
      placeholder={dragging ? t('chat-drop') : asked !== null ? t('chat-instead-example') : suggestion || t('chat-input-example')}
      bind:value={draft.text}
      pieces={piecesOf(draft.text)}
      aria-autocomplete="list"
      aria-controls={suggested ? `${id}-suggest` : undefined}
      aria-activedescendant={suggested ? `${id}-suggest-${suggestions.at}` : undefined}
      oninput={(event) => look(event.currentTarget.value)}
      onblur={() => suggestions.close()}
      {onkeydown}
      {onpaste}
    />
  </div>
  <div class="tools">
    <Menu
      icon="plus"
      label={t('chat-attach')}
      items={[
        { label: t('chat-attach-files'), icon: 'file', onclick: () => void draft.choose() },
        { label: t('chat-attach-secret'), icon: 'lock', onclick: () => (secret = true) },
        ...(written ? [{ label: t('chat-shelve'), icon: 'archive' as const, lined: true, onclick: shelve }] : []),
      ]}
    />
    {#if shelf.length}<Menu icon="archive" label={t('chat-shelf')} items={shelf} />{/if}
    <div class="options">
      {#if agents.length > 1 && own}<ChoiceButton label={t('chat-agent')} value={own.name} image={own.icon} items={agentItems} />{/if}
      {#each view.options as option (option.id)}
        {#if typeof option.value === 'boolean'}
          <button type="button" class="switch" tabindex="0" aria-pressed={option.value} data-tooltip={option.detail || undefined} onclick={() => chat.choose(option.id, !option.value)}>{option.name}</button>
        {:else if option.picks.length}
          <ChoiceButton label={option.name || t('chat-mode')} value={now(option)} items={items(option)} />
        {/if}
      {/each}
    </div>
    {#if suggestion}<span class="hint">{t('chat-suggestion')}</span>{/if}
    <!-- 失敗した後などに残った指示も、取り消せるように -->
    {#if working || view.queue.length}<IconButton icon="square" size={16} label={view.phase === 'stopping' ? t('chat-stop-force') : working ? t('chat-stop') : t('chat-queue-back')} onclick={stop} />{/if}
    {#if view.usage}<ContextButton {chat} usage={view.usage} compactable={view.can.compact && !working && !view.queue.length} />{/if}
    {#if view.title}<ChatMenu {chat} {view} {working} />{/if}
    <IconButton icon="arrow-up" size={16} {label} disabled={!ready} onclick={() => send()} />
  </div>
</div>
{#if secret}<SecretDialog {chat} onClose={() => (secret = false)} />{/if}
{#if many}<ManyDialog {chat} {agents} onClose={() => (many = false)} />{/if}
{#if suggested && root}
  <SuggestList id="{id}-suggest" label={suggestions.kind === 'command' ? t('chat-suggest-commands') : t('chat-suggest-files')} rows={suggestions.rows} at={suggestions.at} anchor={root} onPick={pick} onPoint={(at) => (suggestions.at = at)} />
{/if}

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

  .composer:focus-within,
  .dragging {
    border-color: var(--focus);
  }

  .dragging {
    background: var(--raised);
  }

  .text {
    overflow-y: auto;
    max-height: 35vh;
    /* 長い文を一度に入れてスクロールバーが出ると、次に打つまで、右端の文字が隠れる */
    scrollbar-gutter: stable;
  }

  .attached {
    overflow-y: auto;
    max-height: 20vh;
    /* 外すボタンが、角からはみ出す分 */
    margin: -6px;
    padding: 6px;
  }

  p {
    margin: 0;
    color: var(--err);
    font-size: var(--text-m);
  }

  .note {
    color: var(--muted);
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

  .hint {
    flex: none;
    align-self: center;
    color: var(--muted);
    font-size: var(--text-s);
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
