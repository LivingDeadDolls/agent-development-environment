<script lang="ts">
  import { onMount } from 'svelte';
  import { getTranslate } from '../../../app/context.ts';
  import Button from '../../../components/Button.svelte';
  import TextArea from '../../../components/TextArea.svelte';
  import { rangeOf, type Writing } from '../../../domain/review.ts';

  /** メモを書く欄。text は、描き直しても残るように、置く側が持つ。focus なら、出たときにキーボードを受け取る。onLeave は、何も打たずに離れたとき。 */
  interface Props {
    writing: Writing;
    text: string;
    focus: boolean;
    onSave: () => void;
    onCancel: () => void;
    onLeave: () => void;
  }
  let { writing, text = $bindable(), focus, onSave, onCancel, onLeave }: Props = $props();
  const t = getTranslate();
  let area: ReturnType<typeof TextArea>;
  const range = $derived(rangeOf(writing.from, writing.to));
  onMount(() => void (focus && area.focus()));

  function onfocusout({ relatedTarget, currentTarget }: FocusEvent & { currentTarget: HTMLElement }) {
    // ほかのアプリへ移っただけなら、残す
    if (!text.trim() && document.hasFocus() && !currentTarget.contains(relatedTarget as Node | null)) onLeave();
  }

  function onkeydown(event: KeyboardEvent) {
    // 変換の途中の Enter と Escape は、変換のもの（WebKit は、変換を終えるキーに isComposing を付けず、keyCode を 229 にする）
    if (event.isComposing || event.keyCode === 229) return;
    // 打ったものがあれば、Escape では消さない
    if (event.key === 'Escape' && !text.trim()) onCancel();
    else if (event.key === 'Enter' && event.metaKey && text.trim()) onSave();
    else return;
    event.preventDefault();
  }
</script>

<!-- 余白を押しても、欄からキーボードを外さない -->
<div class="editor" data-hold role="presentation" {onfocusout} onpointerdown={(event) => (event.target as Element).closest('textarea, button') || event.preventDefault()}>
  <span>{t('note-on', { range })}</span>
  <div class="field"><TextArea bind:this={area} label={t('note-text')} placeholder={t('note-hint')} bind:value={text} {onkeydown} /></div>
  <div class="buttons">
    <Button label={t('dialog-cancel')} size="small" onclick={onCancel} />
    <Button label={writing.note === null ? t('note-add') : t('note-save')} size="small" primary disabled={!text.trim()} onclick={onSave} />
  </div>
</div>

<style>
  .editor {
    position: sticky;
    left: 0;
    display: grid;
    gap: var(--space-2);
    box-sizing: border-box;
    width: min(100cqi, 720px);
    padding: var(--space-2) var(--space-3);
    border-block: 1px solid var(--line);
    border-inline-start: 2px solid var(--accent);
    background: var(--panel);
    font-family: -apple-system, BlinkMacSystemFont, 'Hiragino Sans', sans-serif;
    font-size: var(--text-m);
  }

  span {
    color: var(--muted);
    font-size: var(--text-s);
    user-select: none;
  }

  .field {
    overflow-y: auto;
    max-height: 30vh;
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
  }

  .field:focus-within {
    border-color: var(--focus);
  }

  .buttons {
    display: flex;
    gap: var(--space-2);
    justify-content: flex-end;
  }
</style>
