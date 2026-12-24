<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { getAttempt, getTranslate, getWorkspace } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import TextArea from '../../components/TextArea.svelte';
  import type { Task } from '../../domain/workspace.ts';

  /** タスクのメモ。エージェントが CLI から書いたものも、ここで直せる。 */
  let { task, onClose }: { task: Task; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
  /** 開いたときのメモ */
  let opened = untrack(() => task.note);
  let note = $state(untrack(() => task.note));
  let area: TextArea;
  onMount(() => area.focus());

  /** 開いている間に、エージェントが CLI で書いていたら、下に足して見せ、保存はもう一度押してもらう */
  async function save(): Promise<string | null> {
    const now = workspace.board.tasks.find(({ id }) => id === task.id)?.note ?? opened;
    if (now === opened) return attempt(() => workspace.changeTasks([task.id], { note }));
    opened = now;
    if (!note.includes(now)) note = `${note.trimEnd()}\n\n${now}`.trimStart();
    return t('task-note-changed');
  }

  /** 改行できる欄なので、⌘Enter で保存する */
  function onkeydown(event: KeyboardEvent) {
    if (event.key !== 'Enter' || !event.metaKey) return;
    event.preventDefault();
    (event.target as HTMLTextAreaElement).form?.requestSubmit();
  }
</script>

<Dialog title={t('task-note-title', { task: task.title })} submit={t('task-note-submit')} cancel={t('dialog-cancel')} unsaved={() => (note === opened ? null : t('task-note-unsaved'))} run={save} {onClose}>
  <div><TextArea bind:this={area} label={t('task-note-label')} bind:value={note} maxlength={4000} {onkeydown} /></div>
</Dialog>

<style>
  div {
    overflow-y: auto;
    min-height: 96px;
    max-height: 50vh;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
    font-size: var(--text-l);
  }

  div:focus-within {
    border-color: var(--focus);
  }
</style>
