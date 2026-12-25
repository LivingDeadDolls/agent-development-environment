<script lang="ts">
  import { getProjects, getTranslate } from '../../app/context.ts';
  import Button from '../../components/Button.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import MenuList from '../../components/MenuList.svelte';

  /** プロジェクトの足し方を選ぶ。first は、まだ 1 つも無いとき（隠さずに、ボタンを並べる）。 */
  let { first }: { first: boolean } = $props();
  const t = getTranslate();
  const projects = getProjects();
  const id = $props.id();
  const choose = () => void projects.choose();
  const others = $derived([
    { label: t('menu-project-clone'), onclick: () => (projects.asking = { kind: 'clone' }) },
    { label: t('menu-project-new'), onclick: () => (projects.asking = { kind: 'new' }) },
  ]);
</script>

{#if first}
  <div>
    <Button icon="folder-plus" size="wide" label={t('project-add')} data-tooltip={t('project-add-hint')} disabled={projects.choosing} onclick={choose} />
    {#each others as { label, onclick } (label)}<Button size="wide" {label} {onclick} />{/each}
  </div>
{:else}
  <IconButton icon="folder-plus" size={16} label={t('project-add')} popovertarget={id} aria-haspopup="menu" />
  <MenuList {id} label={t('project-add')} items={[{ label: t('project-add-folder'), onclick: choose }, ...others]} />
{/if}

<style>
  div {
    display: grid;
    gap: var(--space-2);
  }
</style>
