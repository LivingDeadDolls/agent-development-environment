<script lang="ts">
  import { onMount } from 'svelte';
  import { getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import ChoiceButton from '../../components/ChoiceButton.svelte';
  import TextArea from '../../components/TextArea.svelte';
  import type { NoteKind, Spot } from '../../domain/page.ts';

  /** 選んだ要素の近くに出す、メモを書く札。text は、書きかけ。 */
  let { spot, scale, text = $bindable(''), onAdd, onClose }: { spot: Spot; scale: number; text?: string; onAdd: (kind: NoteKind) => void; onClose: () => void } = $props();
  const t = getTranslate();
  const names: Record<NoteKind, () => string> = { change: () => t('page-note-change'), ask: () => t('page-note-ask') };

  let card: HTMLFormElement;
  let area: TextArea;
  let kind = $state<NoteKind>('change');
  let at = $state({ x: 0, y: 0 });

  onMount(() => {
    const { clientWidth, clientHeight } = card.offsetParent!;
    const { x, y, height } = spot.box;
    const [below, above] = [(y + height) * scale + 8, y * scale - card.offsetHeight - 8];
    // 要素の下、入らなければ上、どちらも入らなければ（大きな要素）、下の端に重ねる
    const fits = below + card.offsetHeight <= clientHeight - 8 ? below : above >= 8 ? above : clientHeight - card.offsetHeight - 8;
    at = { x: Math.max(8, Math.min(x * scale, clientWidth - card.offsetWidth - 8)), y: Math.max(8, fits) };
    area.focus();
  });

  const submit = () => text.trim() && onAdd(kind);

  function onkeydown(event: KeyboardEvent) {
    // 日本語の変換を確定する Enter や、やめる Escape（FindBar と同じ）
    if (event.isComposing || event.keyCode === 229) return;
    if (event.key === 'Escape') onClose();
    else if (event.key === 'Enter' && !event.shiftKey && !event.altKey) submit();
    else return;
    event.preventDefault();
  }
</script>

<form
  bind:this={card}
  style:left="{at.x}px"
  style:top="{at.y}px"
  onsubmit={(event) => {
    event.preventDefault();
    submit();
  }}
>
  <div class="text"><TextArea bind:this={area} label={t('page-note-text')} placeholder={t('page-note-example')} bind:value={text} {onkeydown} /></div>
  <div class="tools">
    <ChoiceButton label={t('page-note-kind')} value={names[kind]()} items={(['change', 'ask'] as const).map((one) => ({ label: names[one](), selected: one === kind, onclick: () => (kind = one) }))} />
    <span></span>
    <Button label={t('dialog-cancel')} size="small" onclick={onClose} />
    <Button label={t('page-note-add')} size="small" type="submit" primary disabled={!text.trim()} />
  </div>
</form>

<style>
  form {
    position: absolute;
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    box-sizing: border-box;
    width: 320px;
    max-width: calc(100% - 16px);
    padding: var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    background: var(--raised);
    box-shadow: var(--shadow-float);
    font-size: var(--text-m);
    cursor: default;
  }

  .text {
    overflow-y: auto;
    min-height: 40px;
    max-height: 30vh;
  }

  .tools {
    display: flex;
    /* スマートフォンの大きさの画面では、1 行に入らない */
    flex-wrap: wrap;
    gap: var(--space-2);
    align-items: center;
  }

  span {
    flex: 1;
  }
</style>
