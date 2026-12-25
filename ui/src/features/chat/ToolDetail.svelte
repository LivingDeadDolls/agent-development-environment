<script lang="ts">
  import { untrack } from 'svelte';
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getFormat, getTranslate } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import { unseen, type Detail } from '../../domain/chat.ts';
  import type { Message } from '../../domain/translate.ts';
  import DiffView from './DiffView.svelte';
  import Picture from './Picture.svelte';
  import Reply from './Reply.svelte';

  /** 道具の呼び出しの中身。大きいことがあるので、開いてから読む。 */
  interface Props {
    chat: Chat;
    number: number;
    /** 増えたら、読み直す */
    changes: number;
    /** 途中で切れていない題 */
    title: string;
    /** 許可の前か。題は、置く側が出している */
    asking?: boolean;
    openLink: (href: string) => void;
  }
  let { chat, number, changes, title, asking = false, openLink }: Props = $props();
  const t = getTranslate();
  const format = getFormat();
  let detail = $state.raw<Detail | null>(null);
  let error = $state.raw<Message | null>(null);
  let reading = false;

  /** 続けて何度も変わる間は、読み終えるたびに、最後の 1 回だけを読み直す */
  async function read() {
    if (reading) return;
    reading = true;
    for (let seen = -1; seen !== changes; ) {
      seen = changes;
      try {
        detail = await chat.port.detail(chat.id, number);
      } catch (e) {
        error = toMessage(e);
      }
    }
    reading = false;
  }
  $effect(() => {
    void changes;
    untrack(() => void read());
  });

  const plain = (value: unknown) => (typeof value === 'string' ? value : JSON.stringify(value));
  /** 1 行に 1 つの「名前: 値」。改行の入ったコマンドを、JSON の \n で読ませない */
  const shown = (value: unknown) => (value && typeof value === 'object' && !Array.isArray(value) ? Object.entries(value).map(([name, one]) => `${name}: ${plain(one)}`).join('\n') : plain(value));
  /** 渡したものと、返ってきたもの。許可の前には、渡したものを漏らさず見せる。ほかは、出すものが無いときだけ */
  const raw = $derived.by(() => {
    if (!detail) return [];
    const bare = !detail.content.length && !detail.log;
    return [asking ? unseen(detail, title) : bare ? detail.input : null, bare ? detail.output : null].filter((value) => value !== null);
  });
</script>

<div class="detail">
  {#if !asking && (title.length > 60 || title.includes('\n'))}<pre class="title">{title}</pre>{/if}
  {#if error}<p>{format(error.key, error.args)}</p>{/if}
  {#each detail?.content ?? [] as content, i (i)}
    {#if content.type === 'text'}
      <Reply text={content.text} {openLink} />
    {:else if content.type === 'diff'}
      <DiffView {...content} onOpen={() => openLink(content.path)} />
    {:else if content.type === 'image'}
      <Picture src="data:{content.mime};base64,{content.data}" />
    {:else}
      <p>{t('chat-content-other', { kind: content.kind })}</p>
    {/if}
  {/each}
  {#if detail?.log}<pre>{detail.log}</pre>{/if}
  {#each raw as value, i (i)}<pre>{shown(value)}</pre>{/each}
</div>

<style>
  .detail {
    display: grid;
    gap: var(--space-2);
    overflow: auto;
    min-width: 0;
    max-height: 50vh;
  }

  pre {
    overflow-x: auto;
    margin: 0;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
    font-family: ui-monospace, Menlo, monospace;
    font-size: var(--text-s);
    line-height: 1.5;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }

  p {
    margin: 0;
    color: var(--muted);
  }
</style>
