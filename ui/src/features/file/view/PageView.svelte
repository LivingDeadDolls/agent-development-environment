<script lang="ts">
  import { getFiles, getTranslate, getWorkspace } from '../../../app/context.ts';
  import { toMessage } from '../../../app/to-message.ts';
  import Button from '../../../components/Button.svelte';
  import { baseName } from '../../../domain/document.ts';
  import Frame from './Frame.svelte';
  import type { ViewProps } from './props.ts';

  /**
   * HTML のページ。同じ作業フォルダの画像・CSS・スクリプトは読めるが、中身を取り出すことはできない（apps/desktop/src/work.rs）。保存すると、読み直す。
   * 外の読み込みは、許すまで止める。
   */
  let { task, file, url, focused }: ViewProps = $props();
  const t = getTranslate();
  const { port } = getFiles();
  const workspace = getWorkspace();
  /** 外の読み込みを許しているか。聞くまでは null で、まだ見せない（許しているのに、止めて見せないように） */
  let online = $state<boolean | null>(null);
  const ask = (allow: boolean) => void port.online(task, file.path, allow).then((now) => (online = now)).catch((e) => (workspace.error = toMessage(e)));
  $effect(() => ask(false));
  /** 外のものを読み込もうとしているか */
  const outside = $derived(/(?:\ssrc|<link\b[^>]*\shref)\s*=\s*["']?\s*(?:https?:)?\/\/|@import\s|\burl\(\s*["']?https?:|\bfrom\s*["']https?:/i.test(file.text));
</script>

<div class="page">
  {#if outside && online === false}
    <div class="bar" role="status"><span>{t('page-offline')}</span><Button label={t('page-online')} size="small" onclick={() => ask(true)} /></div>
  {/if}
  {#if online !== null}
    {#key online}<Frame src={url} label={baseName(file.path)} {focused} scripts />{/key}
  {/if}
</div>

<style>
  .page {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .bar {
    display: flex;
    flex: none;
    gap: var(--space-3);
    align-items: center;
    padding: var(--space-1) var(--space-3);
    border-block-end: 1px solid var(--line);
    color: var(--muted);
    font-size: var(--text-m);
  }

  .bar span {
    flex: 1;
  }
</style>
