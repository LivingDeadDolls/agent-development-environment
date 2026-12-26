<script lang="ts">
  import { agentsIn, recipients, type Agent } from '../../app/agents.ts';
  import { getHost, getLayouts, getPages, getPlugins, getTranslate, getWorkspace } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import MenuList from '../../components/MenuList.svelte';
  import TextArea from '../../components/TextArea.svelte';
  import type { Note, Picture } from '../../domain/page.ts';
  import type { Recipient } from '../../domain/review.ts';

  /** ページの下の帯。付けたメモと、撮った画像を並べ、エージェントにまとめて渡す。 */
  interface Props {
    tab: string;
    task: number;
    notes: Note[];
    picture: Picture | null;
    onRemove: (note: number) => void;
    onSketch: () => void;
    /** 画像を外す */
    onDrop: () => void;
    onGive: (to: Recipient, text: string) => Promise<boolean>;
  }
  let { tab, task, notes, picture, onRemove, onSketch, onDrop, onGive }: Props = $props();
  const t = getTranslate();
  const workspace = getWorkspace();
  const id = $props.id();
  const [host, layouts, pages, plugins] = [getHost(), getLayouts(), getPages(), getPlugins()];

  let text = $state('');
  let busy = $state(false);
  let copied = $state(false);
  let agents = $state.raw<Agent[]>([]);

  /** メニューを開くときに聞く */
  const look = async () => void (agents = await agentsIn(task, layouts, plugins.agentName, workspace.labelOf(task), t).catch(() => []));
  async function give(to: Recipient) {
    busy = true;
    if (await onGive(to, text)) text = '';
    busy = false;
  }

  /** エージェントに渡すのと同じ文を写す */
  async function copy() {
    const letter = notes.length ? await pages.port.notes(tab).catch(() => null) : (picture?.file ?? null);
    if (!letter) return;
    host.copy(letter);
    copied = true;
    setTimeout(() => (copied = false), 1500);
  }
</script>

<section class="painted" aria-label={t('page-give-title')}>
  {#if notes.length}
    <ol>
      {#each notes as note (note.id)}
        <!-- CLI（browser notes）と同じ番号 -->
        <li>
          <b>{note.id}</b>
          <code data-tooltip={note.selector}>{note.label}</code>
          <span>{note.kind === 'ask' ? `${t('page-note-ask')}: ` : ''}{note.text}</span>
          <IconButton icon="close" size={12} label={t('page-note-remove')} onclick={() => onRemove(note.id)} />
        </li>
      {/each}
    </ol>
  {/if}
  {#if picture}
    <div class="picture">
      <img src={picture.url} alt={t('page-shot-taken')} />
      <div class="text"><TextArea label={t('page-give-text')} placeholder={t('page-give-example')} bind:value={text} /></div>
      <IconButton icon="pencil" label={t('page-sketch')} onclick={onSketch} />
      <IconButton icon="close" size={12} label={t('page-shot-remove')} onclick={onDrop} />
    </div>
  {/if}
  <div class="tools">
    <Button label={copied ? t('page-copied') : notes.length ? t('page-give-copy') : t('file-copy-path')} size="small" onclick={copy} />
    <Button label={t('page-give')} size="small" primary disabled={busy} popovertarget={id} aria-haspopup="menu" onpointerdown={look} onkeydown={look} />
    <MenuList {id} label={t('page-give')} items={recipients(agents, plugins, t, give)} />
  </div>
</section>

<style>
  section {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: var(--space-2);
    max-height: 45%;
    padding: var(--space-2) var(--space-3);
    border-block-start: 1px solid var(--line);
    background: var(--panel-veil);
    font-size: var(--text-m);
  }

  ol {
    display: grid;
    gap: var(--space-1);
    overflow-y: auto;
    min-height: 0;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: grid;
    grid-template-columns: auto auto minmax(0, 1fr) auto;
    gap: var(--space-2);
    align-items: center;
  }

  /* ページの上の印（Picker）と同じ */
  b {
    padding: 0 6px;
    border-radius: var(--radius-l);
    background: var(--focus);
    color: var(--on-accent);
    font-size: var(--text-s);
    line-height: 16px;
  }

  code {
    max-width: 180px;
    overflow: hidden;
    color: var(--muted);
    font-family: var(--mono);
    font-size: var(--text-s);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  li span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .picture,
  .tools {
    display: flex;
    gap: var(--space-2);
    align-items: center;
  }

  .tools {
    justify-content: flex-end;
  }

  img {
    flex: none;
    max-width: 120px;
    max-height: 64px;
    border: 1px solid var(--line);
    border-radius: var(--radius-s);
  }

  .text {
    flex: 1;
    overflow-y: auto;
    min-width: 0;
    max-height: 96px;
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
  }

  .text:focus-within {
    border-color: var(--focus);
  }
</style>
