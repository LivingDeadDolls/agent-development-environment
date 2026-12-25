<script lang="ts">
  import { getFormat, getProjects, getTranslate } from '../../app/context.ts';
  import type { Clone } from '../../app/projects.svelte.ts';
  import Button from '../../components/Button.svelte';
  import IconButton from '../../components/IconButton.svelte';
  import Meter from '../../components/Meter.svelte';

  /** 裏で取ってきているリポジトリ 1 つ。終わると、プロジェクトの行に替わる。 */
  let { clone }: { clone: Clone } = $props();
  const t = getTranslate();
  const format = getFormat();
  const projects = getProjects();
  const { id, name, percent, error } = $derived(clone);
</script>

<section aria-label={t('project-clone')}>
  <div>
    <b>{name}</b>
    {#if !error}<span>{t('project-cloning', { percent })}</span>{/if}
    <IconButton icon="close" size={12} label={error ? t('dialog-close') : t('project-clone-stop', { project: name })} onclick={() => projects.cancel(id)} />
  </div>
  {#if error}
    <p role="alert">{format(error.key, error.args)}</p>
    <Button size="small" label={t('task-retry')} onclick={() => projects.retry(id)} />
  {:else}
    <Meter ratio={percent} />
  {/if}
</section>

<style>
  section {
    display: grid;
    gap: var(--space-1);
    justify-items: start;
    padding: var(--space-2) var(--space-3);
    border-block-start: 1px solid var(--line);
    font-size: var(--text-m);
  }

  section > :global(:not(button)) {
    width: 100%;
  }

  div {
    display: flex;
    gap: var(--space-2);
    align-items: center;
  }

  b {
    overflow: hidden;
    flex: 1;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  span {
    color: var(--muted);
    font-size: var(--text-s);
  }

  p {
    margin: 0;
    color: var(--err);
    font-size: var(--text-s);
    line-height: 1.5;
    overflow-wrap: anywhere;
  }
</style>
