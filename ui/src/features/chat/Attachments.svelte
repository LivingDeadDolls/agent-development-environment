<script lang="ts">
  import type { Chat } from '../../app/chat.svelte.ts';
  import { getTranslate } from '../../app/context.ts';
  import Icon from '../../components/Icon.svelte';
  import ImageDialog from '../../components/ImageDialog.svelte';
  import type { Attachment } from '../../domain/draft.ts';
  import ExcerptDialog from './ExcerptDialog.svelte';
  import Spinner from './Spinner.svelte';

  type Excerpt = Extract<Attachment, { type: 'excerpt' }>;

  /** 指示に付けたもの。画像と抜き出した文は、押すと中身を見られる。onRemove があれば（まだ送っていない）、外したり、コメントを付けたりできる。busy なら、付けている途中のものがある。 */
  interface Props {
    chat: Chat;
    items: Attachment[];
    busy?: boolean;
    onRemove?: (id: number) => void;
  }
  let { chat, items, busy = false, onRemove }: Props = $props();
  const t = getTranslate();
  let shown = $state.raw<{ name: string; url: string } | null>(null);
  let reading = $state.raw<Excerpt | null>(null);
  const ICONS = { file: 'file', diff: 'branch', terminal: 'terminal', page: 'box-out', reply: 'chat', text: 'list', secret: 'lock' } as const;

  /** 小さい画像。変わらないので、1 回だけ読む（状態が届くたびに読み直すと、消えて見える） */
  const pictures = new Map<number, Promise<string | null>>();
  function pictureOf(id: number): Promise<string | null> {
    const found = pictures.get(id) ?? chat.port.image(chat.id, id, true).catch(() => null);
    pictures.set(id, found);
    return found;
  }

  async function show({ id, name }: Attachment) {
    const url = await chat.port.image(chat.id, id, false).catch(() => null);
    if (url) shown = { name, url };
  }
</script>

<ul aria-label={t('chat-attachments')}>
  {#each items as item (item.id)}
    <li>
      {#if item.type === 'image'}
        <!-- tabindex: 書かないと、WebKit は Tab でボタンに止まらない -->
        <button type="button" class="picture" tabindex="0" aria-label={item.name} data-tooltip={item.name} onclick={() => show(item)}>
          {#await pictureOf(item.id) then url}{#if url}<img src={url} alt="" draggable="false" />{/if}{/await}
        </button>
      {:else if item.type === 'excerpt'}
        <button type="button" class="file" tabindex="0" data-tooltip={item.brief} onclick={() => (reading = item)}>
          <Icon name={ICONS[item.source]} size={14} /><span class="name">{item.name}</span>{#if item.note}<span class="note">{item.note}</span>{/if}
        </button>
      {:else}
        <span class="file" data-tooltip={item.path}><Icon name={item.folder ? 'folder' : 'file'} size={14} /><span class="name">{item.name}</span></span>
      {/if}
      {#if onRemove}
        <button type="button" class="remove" tabindex="0" aria-label={t('chat-detach', { name: item.name })} data-tooltip={t('chat-detach', { name: item.name })} onclick={() => onRemove(item.id)}><Icon name="close" size={10} /></button>
      {/if}
    </li>
  {/each}
  {#if busy}<li class="busy" role="status"><Spinner />{t('chat-attaching')}</li>{/if}
</ul>
{#if reading}<ExcerptDialog {chat} item={reading} editable={!!onRemove} onClose={() => (reading = null)} />{/if}
{#if shown}<ImageDialog {...shown} close={t('dialog-close')} onClose={() => (shown = null)} />{/if}

<style>
  ul {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    align-items: center;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    position: relative;
    display: flex;
    min-width: 0;
    max-width: 100%;
  }

  .picture {
    display: grid;
    place-items: center;
    overflow: hidden;
    width: 56px;
    height: 56px;
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    background: var(--panel);
  }

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .file {
    display: flex;
    gap: var(--space-1);
    align-items: center;
    box-sizing: border-box;
    max-width: 280px;
    height: 28px;
    padding-inline: var(--space-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--panel);
    font-size: var(--text-m);
  }

  .file > :global(svg) {
    flex: none;
    color: var(--muted);
  }

  button.file:hover {
    background: var(--raised);
  }

  .note {
    color: var(--muted);
  }

  /* コメントが長くても、名前は見えるように */
  .name:has(+ .note) {
    flex: none;
    max-width: 60%;
  }

  .note,
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* 右上の角に重ねる */
  .remove {
    position: absolute;
    inset: -5px -5px auto auto;
    display: grid;
    place-items: center;
    width: 16px;
    height: 16px;
    border: 1px solid var(--line);
    border-radius: 50%;
    background: var(--raised);
    color: var(--fg);
  }

  .remove:hover {
    background: var(--line);
  }

  button:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
  }

  .busy {
    gap: var(--space-1);
    align-items: center;
    color: var(--muted);
    font-size: var(--text-m);
  }
</style>
