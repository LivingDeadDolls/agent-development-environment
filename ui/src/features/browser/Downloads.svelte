<script lang="ts">
  import { getPages, getTranslate, getWorkspace } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import IconButton from '../../components/IconButton.svelte';
  import Spinner from '../../components/Spinner.svelte';
  import Meter from '../../components/Meter.svelte';
  import type { Saving } from '../../domain/page.ts';

  /** ダウンロードの棚。押すと開く一覧。1 つも無ければ、ボタンも出さない。 */
  const t = getTranslate();
  const pages = getPages();
  const workspace = getWorkspace();
  const id = $props.id();
  let button = $state<HTMLDivElement>();
  let at = $state({ right: 0, top: 0 });

  const going = $derived(pages.savings.filter(({ now }) => now === 'going'));
  const attempt = (act: Promise<unknown>) => void act.catch((e) => (workspace.error = toMessage(e)));
  const said: Record<Saving['now'], (saving: Saving) => string> = {
    going: ({ percent }) => (percent === null ? t('download-going') : t('download-percent', { percent })),
    done: () => t('download-done'),
    failed: () => t('download-failed'),
    stopped: () => t('download-stopped'),
  };
  const nameOf = ({ file }: Saving) => file.split('/').at(-1) || t('download-going');
</script>

{#if pages.savings.length}
  <div class="button" bind:this={button}>
    <IconButton icon="download" label={going.length ? t('download-count', { count: going.length }) : t('download-title')} popovertarget={id} />
    {#if going.length}<span></span>{/if}
  </div>
  <div
    {id}
    class="shelf"
    popover="auto"
    role="dialog"
    aria-label={t('download-title')}
    style:right="{at.right}px"
    style:top="{at.top}px"
    onbeforetoggle={({ newState }) => {
      if (newState !== 'open') return;
      const { right, bottom } = button!.getBoundingClientRect();
      at = { right: innerWidth - right, top: bottom + 4 };
    }}
  >
    <ul>
      {#each pages.savings.toReversed() as saving (saving.id)}
        <li>
          <div class="text">
            <button type="button" class="name" disabled={saving.now !== 'done'} data-tooltip={saving.file} onclick={() => attempt(pages.port.download('open', saving.id))}>{nameOf(saving)}</button>
            <small>{said[saving.now](saving)}</small>
            {#if saving.now === 'going' && saving.percent !== null}<Meter ratio={saving.percent} />{:else if saving.now === 'going'}<Spinner size={11} />{/if}
          </div>
          {#if saving.now === 'going'}
            <IconButton icon="close" size={12} label={t('download-stop')} onclick={() => attempt(pages.port.download('stop', saving.id))} />
          {:else}
            {#if saving.now === 'done'}<IconButton icon="folder" label={t('file-reveal')} onclick={() => attempt(pages.port.download('reveal', saving.id))} />{/if}
            <IconButton icon="close" size={12} label={t('download-forget')} onclick={() => attempt(pages.forgetSaving(saving.id))} />
          {/if}
        </li>
      {/each}
    </ul>
  </div>
{/if}

<style>
  .button {
    position: relative;
  }

  /* 続いているものがある印 */
  .button span {
    position: absolute;
    inset: 2px 2px auto auto;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent);
    pointer-events: none;
  }

  .shelf {
    inset: auto;
    width: 320px;
    max-width: calc(100vw - 2 * var(--space-4));
    max-height: 50vh;
    overflow-y: auto;
    margin: 0;
    padding: var(--space-1) 0;
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--panel);
    box-shadow: var(--shadow-float);
    color: var(--fg);
    font-size: var(--text-m);
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    gap: var(--space-1);
    align-items: center;
    padding: var(--space-2) var(--space-3);
  }

  .text {
    display: grid;
    flex: 1;
    gap: 2px;
    min-width: 0;
  }

  .name {
    overflow: hidden;
    text-align: start;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .name:hover:enabled {
    text-decoration: underline;
  }

  small {
    color: var(--muted);
    font-size: var(--text-s);
  }
</style>
