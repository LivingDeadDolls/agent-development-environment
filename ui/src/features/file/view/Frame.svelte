<script lang="ts">
  import { getFiles, getTranslate, getWorkspace } from '../../../app/context.ts';
  import { toMessage } from '../../../app/to-message.ts';
  import Dialog from '../../../components/Dialog.svelte';
  import { takeFocus } from './take-focus.svelte.ts';

  /**
   * 本体と別のオリジンの枠。scripts なら、中のスクリプトを動かす（それでも、どのオリジンのものでもないので、本体にも、ほかのファイルの中身にも触れない）。
   * plain は、sandbox を付けない（WebKit は、付けると PDF を出さない）。中に動くものの無い種類だけに使う。
   */
  let { src, label, focused, scripts = false, plain = false }: { src: string; label: string; focused: boolean; scripts?: boolean; plain?: boolean } = $props();
  const t = getTranslate();
  const { port } = getFiles();
  const workspace = getWorkspace();
  let frame = $state<HTMLIFrameElement>();
  takeFocus(
    () => focused,
    () => frame,
  );
  /** 中を押すと、本体はキーボードを失い、枠がその相手になる。中でスクリプトを動かさないもの（PDF など）は、これで気づく */
  function onblur() {
    if (!focused && document.activeElement === frame) frame?.dispatchEvent(new FocusEvent('focusin', { bubbles: true }));
  }
  /** 開いてよいかを聞いている、外のリンク */
  let link = $state<string | null>(null);

  /** 中で起きたこと（apps/desktop/src/in-page.js が知らせる） */
  function onmessage({ source, data }: MessageEvent) {
    if (!frame || source !== frame.contentWindow) return;
    if (typeof data?.link === 'string' && /^(https?|mailto):/.test(data.link)) link = data.link;
    if (typeof data?.composing === 'boolean') frame.dispatchEvent(new CompositionEvent(data.composing ? 'compositionstart' : 'compositionend', { bubbles: true }));
    // このペインを使い始めた（PaneView）
    if (data?.focus === true && !focused) frame.dispatchEvent(new FocusEvent('focusin', { bubbles: true }));
  }
  const open = async (url: string) => {
    await port.openLink(url).catch((e) => (workspace.error = toMessage(e)));
    return null;
  };
</script>

<svelte:window {onmessage} {onblur} />
<!-- svelte-ignore a11y_missing_attribute -->
<iframe bind:this={frame} {src} aria-label={label} sandbox={plain ? undefined : scripts ? 'allow-scripts' : ''}></iframe>
{#if link}
  <Dialog title={t('link-open-title')} submit={t('link-open')} cancel={t('dialog-cancel')} run={() => open(link!)} onClose={() => (link = null)}><p>{link}</p></Dialog>
{/if}

<style>
  iframe {
    flex: 1;
    min-width: 0;
    min-height: 0;
    border: 0;
    /* 背景を書いていないページは、白い紙に黒い文字のつもりで作られている */
    background: var(--paper);
    color-scheme: light;
  }

  p {
    margin: 0;
    font-size: var(--text-m);
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
