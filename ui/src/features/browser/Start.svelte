<script lang="ts">
  import { getPages, getTranslate } from '../../app/context.ts';
  import Icon from '../../components/Icon.svelte';
  import { frequent, shownAddress, type Server, type Visit } from '../../domain/page.ts';

  /** 何も開いていないタブの中身。タスクのフォルダで動いている開発サーバーと、よく見るページ。 */
  let { task, shown, onGo }: { task: number; shown: boolean; onGo: (url: string) => void } = $props();
  const t = getTranslate();
  const { port } = getPages();
  let servers = $state.raw<Server[]>([]);
  let visits = $state.raw<Visit[]>([]);

  // 出している間に、開発サーバーを動かすことがある
  $effect(() => {
    if (!shown) return;
    const look = () => void port.servers(task).then((all) => (servers = all), () => {});
    look();
    void port.history().then((all) => (visits = frequent(all)), () => {});
    const timer = setInterval(look, 3000);
    return () => clearInterval(timer);
  });
</script>

{#snippet link(url: string, title: string, detail: string)}
  <button type="button" onclick={() => onGo(url)}>
    <Icon name="globe" size={14} />
    <span>{title}</span>
    <small>{detail}</small>
  </button>
{/snippet}

<div class="start painted">
  {#if servers.length}
    <section>
      <h3>{t('start-servers')}</h3>
      {#each servers as { port, command } (port)}{@render link(`http://localhost:${port}/`, `localhost:${port}`, command)}{/each}
    </section>
  {/if}
  {#if visits.length}
    <section>
      <h3>{t('start-frequent')}</h3>
      {#each visits as { url, title } (url)}{@render link(url, title || shownAddress(url), title ? shownAddress(url) : '')}{/each}
    </section>
  {/if}
</div>

<style>
  .start {
    flex: 1;
    overflow-y: auto;
    min-height: 0;
    padding: var(--space-5);
    background: var(--panel-veil);
    font-size: var(--text-m);
  }

  section {
    display: grid;
    max-width: 560px;
    margin: 0 auto var(--space-5);
  }

  h3 {
    margin: 0 0 var(--space-1);
    padding-inline: var(--space-2);
    color: var(--muted);
    font-size: var(--text-s);
    font-weight: 600;
  }

  button {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    padding: var(--space-2);
    border-radius: var(--radius-m);
    text-align: start;
    white-space: nowrap;
  }

  button:hover {
    background: var(--raised);
  }

  button :global(svg) {
    flex: none;
    color: var(--muted);
  }

  span,
  small {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  small {
    flex: 1;
    min-width: 0;
    color: var(--muted);
    font-size: var(--text-s);
    text-align: end;
  }
</style>
