<script lang="ts">
  import { elapsed } from '../../app/clock.ts';
  import { getTranslate } from '../../app/context.ts';
  import { statusLabel } from '../../app/status-label.ts';
  import Icon from '../../components/Icon.svelte';
  import StatusMark from '../../components/StatusMark.svelte';
  import type { Active } from '../../domain/layout.ts';
  import type { Task } from '../../domain/workspace.ts';
  import type { Live } from './live.svelte.ts';

  /** タスクの中のエージェントを 1 行ずつ。押すと、そのタブへ移る。手の空いているものは数だけを出し、押すと広げる。full なら、何を待っているかなども出す。 */
  let { task, live, tabindex = 0, full = false, onShow }: { task: Task; live: Live; tabindex?: 0 | -1; full?: boolean; onShow: (agent: Active) => void } = $props();
  const t = getTranslate();
  const agents = $derived(live.agentsOf(task.id));
  const idle = $derived(agents.filter(({ status }) => !status));
  let open = $state(false);
  /** タスクの名前と同じ題は、繰り返さない */
  const titleOf = (agent: Active) => (agent.title !== task.title && agent.title) || live.nameOf(agent) || agent.title;
</script>

{#snippet row(agent: Active, { status, message, since } = agent, icon = live.iconOf(agent))}
  <li>
    <button type="button" {tabindex} onclick={() => onShow(agent)}>
      {#if status}<StatusMark {status} label={statusLabel(t, status)} detail={message} size={12} />{/if}
      {#if icon}<img src={icon} alt="" width="12" height="12" draggable="false" />{/if}
      <span class="title">{titleOf(agent)}{#if full && message}<small>{message}</small>{/if}</span>
      {#if status && since !== null}<span class="time">{elapsed(since, live.now) ?? t('time-now')}</span>{/if}
    </button>
  </li>
{/snippet}

{#if agents.length}
  <ul>
    {#each agents.filter(({ status }) => status) as agent (agent.pane)}{@render row(agent)}{/each}
    {#if idle.length}
      <li>
        <button type="button" {tabindex} aria-expanded={open} onclick={() => (open = !open)}>
          <span class={['fold', { open }]}><Icon name="chevron-right" size={12} /></span><span class="title">{t('agents-idle', { count: idle.length })}</span>
        </button>
      </li>
      {#if open}{#each idle as agent (agent.pane)}{@render row(agent)}{/each}{/if}
    {/if}
  </ul>
{/if}

<style>
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  button {
    /* カード全体を押せるようにしているもの（TaskRow）より、前に出す */
    position: relative;
    display: flex;
    gap: 6px;
    align-items: center;
    box-sizing: border-box;
    width: 100%;
    padding: 2px 6px;
    border-radius: var(--radius-s);
    color: var(--muted);
    font-size: var(--text-s);
    line-height: 1.5;
    text-align: start;
  }

  button:hover {
    background: color-mix(in srgb, var(--fg) 8%, transparent);
    color: var(--fg);
  }

  img {
    flex: none;
  }

  .title {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  small {
    display: block;
    font-size: inherit;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
  }

  .time {
    flex: none;
    font-variant-numeric: tabular-nums;
  }

  .fold {
    display: grid;
    transition: rotate 150ms;
  }

  .fold.open {
    rotate: 90deg;
  }
</style>
