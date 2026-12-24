<script lang="ts">
  import { untrack } from 'svelte';
  import { agentsIn, recipients, type Agent } from '../../app/agents.ts';
  import { getLayouts, getPlugins, getReviews, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import MenuList from '../../components/MenuList.svelte';

  /** エージェントに頼むボタン。押すと、頼む相手を選ぶ。text は、渡す指示。頼める相手が無ければ、出さない。 */
  let { task, label, text }: { task: number; label: string; text: () => string } = $props();
  const t = getTranslate();
  const plugins = getPlugins();
  const layouts = getLayouts();
  const review = untrack(() => getReviews().of(task));
  const id = $props.id();
  let agents = $state.raw<Agent[]>([]);
  /** メニューを開くときに聞く */
  const look = async () => void (agents = await agentsIn(task, layouts, plugins.isAgent, t).catch(() => []));
  const items = $derived(recipients(agents, plugins, t, (to) => void review.send(to, text())));
</script>

{#if plugins.starters.length || plugins.agents.length}
  <Button {label} size="small" popovertarget={id} aria-haspopup="menu" onpointerdown={look} onkeydown={look} />
  <MenuList {id} {label} {items} />
{/if}
