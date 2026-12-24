<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import Room from './Room.svelte';

  /** 会話のペイン。data は、どの会話か（`{ chat, agent }`）。CLI からは何でも渡せるので、形を確かめる。 */
  interface Props {
    task: number;
    pane: number;
    data: unknown;
    focused: boolean;
    onData: (data: unknown) => Promise<void>;
  }
  let { task, pane, data, focused, onData }: Props = $props();
  const t = getTranslate();
  const shown = $derived((data ?? {}) as { chat?: unknown; agent?: unknown });
</script>

{#if typeof shown.chat === 'number'}
  {#key shown.chat}
    <Room id={shown.chat} agent={String(shown.agent ?? '')} {task} {pane} {focused} {onData} />
  {/key}
{:else}
  <p>{t('chat-missing')}</p>
{/if}

<style>
  p {
    display: grid;
    flex: 1;
    place-items: center;
    margin: 0;
    color: var(--muted);
    font-size: var(--text-m);
  }
</style>
