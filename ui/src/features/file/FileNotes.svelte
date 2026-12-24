<script lang="ts">
  import { untrack } from 'svelte';
  import { getAttempt, getChanges, getDocuments, getLayouts, getPlugins, getReviews, getTranslate, getWorkspace } from '../../app/context.ts';
  import type { OpenFile } from '../../app/documents.svelte.ts';
  import { NoteMenu } from '../../app/note-menu.svelte.ts';
  import { toMessage } from '../../app/to-message.ts';
  import CountMenu from '../../components/CountMenu.svelte';
  import Dialog from '../../components/Dialog.svelte';
  import TextArea from '../../components/TextArea.svelte';
  import { samePath } from '../../domain/changes.ts';
  import { picked, placeOf, rangeOf, type Note, type Places, type Writing } from '../../domain/review.ts';
  import type { LineNote } from './notes.ts';

  /**
   * ファイルに付けたメモを書く欄と、エージェントに渡すメニュー。差分に付けたものと、同じ記録。
   * onNotes は、行の下に出すものを渡す。onEdit は、押されたとき。
   */
  let { task, file, onNotes }: { task: number; file: OpenFile; onNotes: (notes: LineNote[], onEdit: (id: number) => void) => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  const documents = getDocuments();
  const review = untrack(() => getReviews().of(task));
  const menu = new NoteMenu(review, getPlugins(), getLayouts(), t);
  const { port } = getChanges().of(untrack(() => task));
  /** 覚えているのは、リポジトリの一番上から見たパス。作業フォルダが、その中のフォルダのことがある */
  let prefix = $state('');
  const path = $derived(prefix + file.path);
  const own = $derived(review.now.notes.filter((note) => !note.old && samePath(note.path, path)));
  let places = $state.raw<Places>({});

  $effect(() => {
    if (!review.now.notes.length) return;
    void port.read(task).then((now) => (prefix = now?.prefix ?? '')).catch(() => {});
  });
  // 保存されて行が動いたら、今の行を聞き直す
  $effect(() => {
    void file.document?.version;
    const notes = own;
    // 直している間は、ディスクのものとは行が違う。エディターが、直しに合わせて動かす（notes.ts）
    if (!notes.length || untrack(() => file.dirty)) return;
    let gone = false;
    void review.port
      .places(task, 'index', 'work')
      .then((found) => gone || (places = Object.fromEntries(notes.map(({ id }) => [id, found[id] ?? null]))))
      // git で管理していなければ、付けたときの行のまま
      .catch(() => {});
    return () => (gone = true);
  });
  $effect(() => {
    const shown = own.map((note): LineNote => {
      const place = placeOf(note, places);
      const range = rangeOf(...(place ?? [note.from, note.to]));
      return { id: note.id, line: place?.[1] ?? note.to, label: t('note-on', { range }), text: note.text, state: note.sent ? t('note-sent') : place ? null : t('note-lost', { range }) };
    });
    untrack(() => onNotes(shown, edit));
  });

  let writing = $state.raw<Writing | null>(null);
  let text = $state('');
  /** from から to の行（1 から。両端を含む）に、メモを付け始める。 */
  export function add(from: number, to: number) {
    [writing, text] = [{ ...picked(file.text, from, to), note: null }, ''];
  }
  function edit(id: number) {
    const note = own.find((one) => one.id === id);
    if (note) [writing, text] = [{ ...note, note: id }, note.text];
  }
  const keep = () =>
    attempt(async () => {
      const { note, old, from, to, quote, before, after } = writing!;
      if (note !== null) return review.must({ do: 'edit', note, text: text.trim() });
      prefix = (await port.read(task).catch(() => null))?.prefix ?? '';
      await review.must({ do: 'note', path, old, from, to, quote, before, after, text: text.trim() });
    });
  const remove = () => attempt(() => review.must({ do: 'remove', notes: [writing!.note!] }));
  function onkeydown(event: KeyboardEvent & { currentTarget: HTMLTextAreaElement }) {
    // 変換の途中の Enter は、変換のもの
    if (event.isComposing || event.keyCode === 229 || event.key !== 'Enter' || !event.metaKey) return;
    event.preventDefault();
    event.currentTarget.form?.requestSubmit();
  }

  /** ほかのファイルに付けたものも、一覧から開ける */
  function show(note: Note) {
    if (!note.path.startsWith(prefix)) return;
    const [line] = placeOf(note, places) ?? [note.from];
    void documents.go(task, note.path.slice(prefix.length), { line, column: 0 }, false).catch((e) => (workspace.error = toMessage(e)));
  }
</script>

{#if review.now.notes.length}
  <CountMenu icon="chat" count={menu.left} label={t('note-menu', { count: menu.left })} items={menu.items(places, show)} disabled={menu.sending} onOpen={menu.look} />
{/if}
{#if writing}
  <Dialog
    title={t('note-on', { range: rangeOf(writing.from, writing.to) })}
    submit={writing.note === null ? t('note-add') : t('note-save')}
    cancel={t('dialog-cancel')}
    disabled={!text.trim()}
    hold={!!text.trim()}
    run={keep}
    other={writing.note === null ? undefined : { label: t('note-remove'), run: remove }}
    onClose={() => (writing = null)}
  >
    {#if writing.quote.trim()}<pre>{writing.quote}</pre>{/if}
    <div class="field"><TextArea label={t('note-text')} placeholder={t('note-hint')} bind:value={text} {onkeydown} /></div>
  </Dialog>
{/if}

<style>
  pre {
    overflow: auto;
    max-height: 6lh;
    margin: 0;
    padding: var(--space-2);
    border-radius: var(--radius-m);
    background: var(--raised);
    color: var(--muted);
    font-family: Menlo, 'Terminal CJK', monospace;
    font-size: var(--text-s);
    user-select: text;
  }

  .field {
    overflow-y: auto;
    max-height: 30vh;
    padding: var(--space-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
  }

  .field:focus-within {
    border-color: var(--focus);
  }
</style>
