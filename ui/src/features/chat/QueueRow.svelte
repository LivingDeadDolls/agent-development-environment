<script lang="ts">
  import { tick, untrack } from 'svelte';
  import { getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import Icon from '../../components/Icon.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import TextArea from '../../components/TextArea.svelte';

  /** 送信を待っている指示の 1 行。now は、今すぐ渡せるか。 */
  interface Props {
    text: string;
    /** 付けたものの名前。無ければ空 */
    attached: string;
    editing: boolean;
    now: boolean;
    onGrab: (event: PointerEvent) => void;
    /** 上（-1）か下（1）へ動かす。grip は、つまみ */
    onMove: (by: -1 | 1, grip: HTMLElement) => void;
    onNow: () => void;
    onEdit: () => void;
    /** 直しかけの文が変わった */
    onType: (text: string) => void;
    onSave: (text: string) => void;
    onCancel: () => void;
    onRemove: () => void;
  }
  let { text, attached, editing, now, onGrab, onMove, onNow, onEdit, onType, onSave, onCancel, onRemove }: Props = $props();
  const t = getTranslate();
  let typed = $state('');
  let area = $state<TextArea>();

  $effect(() => {
    if (!editing) return;
    typed = untrack(() => text);
    void tick().then(() => area?.focus());
  });

  function onkeydown(event: KeyboardEvent) {
    // 日本語の変換を確定する Enter や、やめる Escape では動かさない（Composer.svelte と同じ）
    if (event.isComposing || event.keyCode === 229) return;
    if (event.key === 'Enter' && !event.shiftKey && !event.altKey) (typed.trim() || attached) && onSave(typed);
    else if (event.key === 'Escape') onCancel();
    else return;
    event.preventDefault();
    event.stopPropagation();
  }

  function onarrow(event: KeyboardEvent) {
    const by = { ArrowUp: -1, ArrowDown: 1 }[event.key] as -1 | 1 | undefined;
    if (!by) return;
    event.preventDefault();
    onMove(by, event.currentTarget as HTMLElement);
  }
</script>

{#if editing}
  <div class="edit">
    <div class="text"><TextArea bind:this={area} label={t('chat-queue-text')} bind:value={typed} oninput={(event) => onType(event.currentTarget.value)} {onkeydown} /></div>
    <div class="buttons">
      <Button label={t('chat-queue-cancel')} size="small" onclick={onCancel} />
      <Button label={t('chat-queue-save')} size="small" primary disabled={!typed.trim() && !attached} onclick={() => onSave(typed)} />
    </div>
  </div>
{:else}
  <div class="row">
    <button type="button" tabindex="0" class="grip" aria-label={t('chat-queue-move')} data-tooltip={t('chat-queue-move')} onpointerdown={onGrab} onkeydown={onarrow}><Icon name="grip" size={12} /></button>
    <span>{[text, attached && `[${attached}]`].filter(Boolean).join(' ')}</span>
    {#if now}<IconButton icon="corner-up-right" label={t('chat-queue-now')} onclick={onNow} />{/if}
    <IconButton icon="compose" label={t('chat-queue-edit')} onclick={onEdit} />
    <IconButton icon="close" size={12} label={t('chat-queue-remove')} onclick={onRemove} />
  </div>
{/if}

<style>
  .row {
    display: flex;
    gap: var(--space-1);
    align-items: center;
  }

  .grip {
    display: grid;
    flex: none;
    place-items: center;
    width: 18px;
    height: 24px;
    border-radius: var(--radius-s);
    color: var(--muted);
    cursor: grab;
  }

  .grip:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }

  span {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .edit {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin-block: var(--space-1);
    padding: var(--space-2);
    border: 1px solid var(--focus);
    border-radius: var(--radius-m);
    background: var(--bg);
  }

  .text {
    overflow-y: auto;
    max-height: 20vh;
  }

  .buttons {
    display: flex;
    gap: var(--space-2);
    justify-content: flex-end;
  }
</style>
