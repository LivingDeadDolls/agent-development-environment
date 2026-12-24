<script lang="ts">
  import { onDestroy } from 'svelte';
  import { getFiles, getFormat, getTranslate } from '../../../app/context.ts';
  import { toMessage } from '../../../app/to-message.ts';
  import type { Message } from '../../../domain/translate.ts';
  import type { ViewProps } from './props.ts';

  /** フォントの見本。いくつかの大きさと、入っている文字の一部。 */
  let { task, file, url }: ViewProps = $props();
  const t = getTranslate();
  const format = getFormat();
  const { port } = getFiles();
  /** ほかのタブで見ているフォントと、名前がぶつからないように */
  const id = $props.id();
  const SIZES = [12, 16, 24, 36, 60];
  const letters = $derived(['ABCDEFGHIJKLMNOPQRSTUVWXYZ', 'abcdefghijklmnopqrstuvwxyz', '0123456789 !?&@#%()[]{}', t('font-letters')]);
  let family = $state<string | null>(null);
  let error = $state.raw<Message | null>(null);
  let shown: FontFace | null = null;
  let turn = 0;

  const drop = () => shown && document.fonts.delete(shown);
  $effect(() => {
    void url;
    const mine = ++turn;
    void (async () => {
      try {
        const face = new FontFace(`font-${id}-${mine}`, await port.bytes(task, file.path));
        await face.load();
        if (mine !== turn) return;
        drop();
        document.fonts.add(face);
        [shown, family, error] = [face, face.family, null];
      } catch (e) {
        // 読めたのに使えない（壊れている）ときは、Message ではない
        if (mine === turn) error = e instanceof Error ? { key: 'font-failed' } : toMessage(e);
      }
    })();
  });
  onDestroy(() => {
    turn++;
    drop();
  });
</script>

{#if error}
  <p role="alert">{format(error.key, error.args)}</p>
{:else if family}
  <div style:font-family="'{family}'">
    {#each SIZES as size (size)}<p style:font-size="{size}px">{t('font-sample')}</p>{/each}
    <hr />
    {#each letters as line (line)}<p class="letters">{line}</p>{/each}
  </div>
{/if}

<style>
  div {
    flex: 1;
    overflow: auto;
    min-height: 0;
    padding: var(--space-5);
    user-select: text;
  }

  p {
    margin: 0 0 var(--space-4);
    overflow-wrap: anywhere;
  }

  .letters {
    font-size: var(--text-2xl);
  }

  hr {
    margin-block: var(--space-4);
    border: 0;
    border-block-start: 1px solid var(--line);
  }

  [role='alert'] {
    margin: auto;
    color: var(--muted);
    font-size: var(--text-m);
  }
</style>
