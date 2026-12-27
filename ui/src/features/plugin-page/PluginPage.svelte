<script lang="ts">
  import { getFormat, getPlugins, getSettings, getTranslate, getWords } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import { pageOrigin } from '../../domain/plugin.ts';
  import { pageCss } from '../../domain/theme.ts';

  /**
   * プラグインの HTML のページ。本体とは別のオリジンから配り（apps/desktop/src/pages.rs）、sandbox で囲む。
   * どちらかが欠けると、ページから本体の画面とアプリの操作に触れる（ARCHITECTURE.md §3）。
   */
  let { task, kind, data, focused, onData }: { task: number; kind: string; data: unknown; focused: boolean; onData: (data: unknown) => Promise<void> } = $props();
  const t = getTranslate();
  const format = getFormat();
  const words = getWords();
  const plugins = getPlugins();
  const settings = getSettings();
  const page = $derived(plugins.pages.find((one) => one.kind === kind));
  const plugin = $derived(kind.split('.')[0]);
  let frame = $state<HTMLIFrameElement>();
  /** ページが、話を聞けるようになった回数（中で別のページに移ると、増える） */
  let ready = $state(0);

  const css = $derived(pageCss(settings.config, plugins.all));
  $effect(() => {
    if (ready) say({ css, lang: words.locale });
  });

  /** キーボードが、ページの中にある。document.activeElement は、ページからページへ移ると、前のページのままになる */
  let inside = false;
  $effect(() => {
    if (!frame) inside = false;
    // もう中にあるなら奪わない（入力欄を押して選んだとき、その欄から外れてしまう）
    if (!frame || !focused || inside) return;
    // 本体から見て、もうこのページにあることになっていると、focus() は何もしない
    frame.blur();
    frame.focus();
  });

  const say = (what: object) => frame?.contentWindow?.postMessage(what, pageOrigin(plugin));

  /** ページから頼まれたことをして、結果を返す。動かせるのは、そのプラグインのコマンドだけ。 */
  async function answer(id: number, act: () => Promise<unknown>) {
    const asked = ready;
    const back = await act().then(
      (value = null) => ({ id, value }),
      (e) => {
        const { key, args } = toMessage(e);
        return { id, error: format(key, args) };
      },
    );
    // 待つ間に、中で別のページに移った。番号は、ページごとに 1 から始まる
    if (asked === ready) say(back);
  }

  /** 別のタブやタスクに移って、隠れている */
  const hidden = (frame: HTMLIFrameElement) => getComputedStyle(frame).visibility === 'hidden';

  /** 本体で、最後にキーボードを持っていたもの */
  let last: EventTarget | null = null;

  /** ページの中から届いたもの（apps/desktop/src/in-page.js）。中で起きたことは、ここで起きたのと同じに扱う。 */
  function onmessage({ source, origin, data: what }: MessageEvent) {
    // 中で、ほかのプラグインのページに移ることもできる
    if (!frame || source !== frame.contentWindow || origin !== pageOrigin(plugin) || typeof what !== 'object' || !what) return;
    const { ready: began, id, run, args, load, visible, composing, focus } = what;
    if (began) ready++;
    if (typeof run === 'string') void answer(id, () => plugins.port.runFromPage(plugin, run, task, args).then((said) => said ?? ''));
    if (load) void answer(id, async () => data);
    if (visible) void answer(id, async () => !document.hidden && !!frame && !hidden(frame));
    if ('save' in what) void answer(id, () => onData(what.save));
    // 変換できるのは、キーボードを持っているページだけ。隠れたページに、ショートカットを止めさせない
    if (composing === false || (composing === true && inside)) frame.dispatchEvent(new CompositionEvent(composing ? 'compositionstart' : 'compositionend', { bubbles: true }));
    if (typeof focus !== 'boolean') return;
    if (focus && hidden(frame)) {
      // 隠れている間に、自分で取りに来た（返事が届くと、入力欄に戻るなど）。打っている続きが入らないように、元の所に返す
      window.focus();
      if (last instanceof HTMLElement) last.focus();
      return;
    }
    inside = focus;
    if (!inside) return;
    // 開いているメニューは、本体の中を押したときにしか閉じない
    for (const menu of document.querySelectorAll<HTMLElement>('[popover="auto"]:popover-open')) menu.hidePopover();
    // このペインを使い始めた（PaneView）
    frame.dispatchEvent(new FocusEvent('focusin', { bubbles: true }));
    // ほかのアプリから戻ってきた（App の読み直し）
    dispatchEvent(new FocusEvent('focus'));
  }
</script>

<svelte:window {onmessage} onfocusout={({ target }) => (last = target)} />
{#if page}
  <!-- svelte-ignore a11y_missing_attribute -->
  <iframe bind:this={frame} aria-label={page.title} src={page.url} sandbox="allow-scripts allow-same-origin"></iframe>
{:else if plugins.all.length}
  <p>{t('page-missing', { page: kind })}</p>
{/if}

<style>
  iframe {
    flex: 1;
    min-height: 0;
    border: 0;
  }

  p {
    display: grid;
    flex: 1;
    place-items: center;
    margin: 0;
    padding: var(--space-4);
    color: var(--muted);
    font-size: var(--text-m);
    overflow-wrap: anywhere;
  }
</style>
