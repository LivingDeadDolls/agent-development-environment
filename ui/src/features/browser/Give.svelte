<script lang="ts">
  import { getHost, getLayouts, getPages, getPlugins, getTranslate } from '../../app/context.ts';
  import { terminalTitle } from '../../app/terminal-title.ts';
  import Button from '../../components/Button.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import SelectField from '../../components/SelectField.svelte';
  import TextArea from '../../components/TextArea.svelte';
  import { labelOf, type Opened } from '../../domain/layout.ts';
  import type { Note, Picture } from '../../domain/page.ts';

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
    onGive: (to: string, text: string) => Promise<boolean>;
  }
  let { tab, task, notes, picture, onRemove, onSketch, onDrop, onGive }: Props = $props();
  const t = getTranslate();
  const [host, layouts, pages, plugins] = [getHost(), getLayouts(), getPages(), getPlugins()];

  let text = $state('');
  let busy = $state(false);
  let copied = $state(false);
  /** 渡せるタブ。エージェントの動いているターミナルと、会話 */
  let agents = $state.raw<{ value: string; label: string }[]>([]);
  let to = $state('');

  async function find() {
    const all = (await layouts.tabs().catch(() => [])).filter((one) => one.task === task);
    const label = ({ pane, front }: Opened) => ({ number: pane.number, command: front.command, title: front.title });
    const name = (one: Opened) => {
      const own = labelOf(label(one), all.map(label));
      return one.pane.kind === 'chat' && !own.title ? t('tab-chat', { number: own.number }) : terminalTitle(t, own);
    };
    agents = all.filter(({ pane, front }) => pane.kind === 'chat' || plugins.isAgent(front.command)).map((one) => ({ value: `${task}.${one.pane.id}`, label: name(one) }));
    if (!agents.some(({ value }) => value === to)) to = agents.at(-1)?.value ?? '';
  }
  // 出している間に、エージェントを開くことがある
  $effect(() => {
    void find();
    const timer = setInterval(find, 2000);
    return () => clearInterval(timer);
  });

  async function give() {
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

<section aria-label={t('page-give-title')}>
  {#if notes.length}
    <ol>
      {#each notes as note (note.id)}
        <li>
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
    {#if agents.length}
      <SelectField label={t('page-give-to')} inline options={agents} bind:value={to} />
    {:else}
      <p>{t('page-give-nobody')}</p>
    {/if}
    <Button label={copied ? t('page-copied') : notes.length ? t('page-give-copy') : t('file-copy-path')} size="small" onclick={copy} />
    <Button label={t('page-give')} size="small" primary disabled={!to || busy} onclick={give} />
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
    list-style-position: inside;
  }

  li {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    gap: var(--space-2);
    align-items: center;
  }

  code {
    max-width: 180px;
    overflow: hidden;
    color: var(--muted);
    font-family: ui-monospace, Menlo, monospace;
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

  p {
    flex: 1;
    margin: 0;
    color: var(--muted);
    font-size: var(--text-s);
  }
</style>
