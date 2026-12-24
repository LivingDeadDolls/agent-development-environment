<script lang="ts">
  import { getTranslate, getWorkspace } from '../../app/context.ts';
  import { listed } from '../../app/listed.ts';
  import Button from '../../components/Button.svelte';

  /** タスクを整理したすぐ後に出す、元に戻すボタン。しばらくすると消える（乗せている間は消えない）。⌘Z でも戻る。programs は、そのタスクの中で動いているもの。 */
  let { programsOf }: { programsOf: (tasks: number[]) => string[] } = $props();
  const t = getTranslate();
  const { tidy } = getWorkspace();
  /** 出しておく時間（ミリ秒） */
  const STAY = 8000;
  const SAID = { archive: 'undo-archive', restore: 'undo-restore', snooze: 'undo-snooze', pin: 'undo-pin', unpin: 'undo-unpin', state: 'undo-state', parent: 'undo-parent', move: 'undo-move' } as const;
  let held = $state(false);
  const count = $derived(tidy.last?.tasks.length ?? 0);
  /** 一覧から除いても、中のものは止まらない */
  const programs = $derived(tidy.last?.act === 'archive' || tidy.last?.act === 'snooze' ? programsOf(tidy.last.tasks.map(({ id }) => id)) : []);

  $effect(() => {
    if (!tidy.last || held) return;
    const timer = setTimeout(() => (tidy.last = null), STAY);
    return () => clearTimeout(timer);
  });

  /** 整理した後に、欄に打った。そのときの ⌘Z は、打った文字のもの */
  let typed = false;
  $effect(() => {
    void tidy.last;
    typed = false;
  });
  /** 文字を打つ欄か。ターミナルの入力欄は、⌘Z を使わない */
  const isField = (at: EventTarget | null) => at instanceof HTMLElement && (at.matches('input, textarea') || at.isContentEditable) && !at.closest('.xterm');

  function undo() {
    held = false;
    void tidy.undo();
  }
  function onkeydowncapture(event: KeyboardEvent) {
    if (!tidy.last || event.key.toLowerCase() !== 'z' || !event.metaKey || event.shiftKey || document.querySelector('dialog[open]')) return;
    if (typed && isField(document.activeElement)) return;
    event.preventDefault();
    event.stopPropagation();
    undo();
  }
</script>

<svelte:window {onkeydowncapture} oninputcapture={({ target }) => (typed ||= isField(target))} />
<!-- 押そうとしている間に消えないように。pointerenter で見ないのは、止まっているマウスの下に出たときも知らされるため -->
<div role="status" class={{ shown: tidy.last }} onpointermove={() => (held = true)} onpointerleave={() => (held = false)}>
  {#if tidy.last}
    <p>
      {t(SAID[tidy.last.act], { count })}
      {#if programs.length}<span>{t('undo-running', { programs: listed(programs) })}</span>{/if}
    </p>
    <Button label={t('undo-submit')} size="small" onclick={undo} />
  {/if}
</div>

<style>
  .shown {
    display: flex;
    flex: none;
    gap: var(--space-2);
    align-items: center;
    padding: var(--space-2) var(--space-3);
    border-block-start: 1px solid var(--line);
    font-size: var(--text-m);
    line-height: 1.5;
  }

  p {
    flex: 1;
    min-width: 0;
    margin: 0;
  }

  span {
    display: block;
    color: var(--muted);
  }
</style>
