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
  let note = $state(untrack(() => task.note));
  let area: TextArea;
  onMount(() => area.focus());

  /** 改行できる欄なので、⌘Enter で保存する */
  function onkeydown(event: KeyboardEvent) {
    if (event.key !== 'Enter' || !event.metaKey) return;
    event.preventDefault();
    (event.target as HTMLTextAreaElement).form?.requestSubmit();
  }
</script>

<Dialog title={t('task-note-title', { task: task.title })} submit={t('task-note-submit')} cancel={t('dialog-cancel')} run={() => attempt(() => workspace.changeTasks([task.id], { note }))} {onClose}>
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
