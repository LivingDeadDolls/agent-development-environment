<script lang="ts">
  import { MediaQuery } from 'svelte/reactivity';
  import { getFiles, getTranslate, getWorkspace } from '../../../app/context.ts';
  import { toMessage } from '../../../app/to-message.ts';
  import IconButton from '../../../components/IconButton.svelte';
  import Zoom from '../../../components/Zoom.svelte';
  import type { Drawn } from './diagram.ts';

  /** Mermaid の図。書いている途中で間違いになったら、前の図を残して、どこが違うかを出す。inline なら、文書の中に、図の高さで置く。 */
  let { text, inline = false }: { text: string; inline?: boolean } = $props();
  const t = getTranslate();
  const { port } = getFiles();
  const workspace = getWorkspace();
  const dark = new MediaQuery('prefers-color-scheme: dark');
  let drawn = $state.raw<Drawn | null>(null);
  /** 書く人向けの説明（英語） */
  let problem = $state<string | null>(null);
  let turn = 0;
  $effect(() => {
    const [source, night] = [text, dark.current];
    const mine = ++turn;
    void import('./diagram.ts')
      .then(({ draw }) => draw(source, night))
      .then(
        (made) => mine === turn && ([drawn, problem] = [made, null]),
        (e: unknown) => mine === turn && (problem = e instanceof Error ? e.message : String(e)),
      );
    return () => void turn++;
  });
  async function copy() {
    try {
      const { toPng } = await import('./diagram.ts');
      if (drawn) await port.copyPicture(await toPng(drawn));
    } catch (e) {
      workspace.error = toMessage(e);
    }
  }
</script>

<div class={['diagram', { inline }]} style:height={inline && drawn ? `min(60vh, ${Math.ceil(drawn.height) + 24}px)` : undefined}>
  {#if drawn}
    <Zoom {t} src={drawn.url} alt={t('diagram-label')} plain>
      {#snippet tools()}<IconButton icon="copy" label={t('image-copy')} onclick={() => void copy()} />{/snippet}
    </Zoom>
  {/if}
</div>
{#if problem}<p role="alert">{t('diagram-problem', { detail: problem })}</p>{/if}

<style>
  .diagram {
    display: flex;
    flex: 1;
    min-width: 0;
    min-height: 0;
  }

  .inline {
    flex: none;
    margin-block: var(--space-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    overflow: hidden;
  }

  p {
    flex: none;
    margin: 0;
    padding: var(--space-2) var(--space-3);
    color: var(--warn);
    font-size: var(--text-s);
    overflow-wrap: anywhere;
    white-space: pre-wrap;
    user-select: text;
  }
</style>
