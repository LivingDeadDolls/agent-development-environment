<script lang="ts">
  import { onMount } from 'svelte';
  import { getWorkspace } from '../../app/context.ts';
  import type { Project } from '../../domain/workspace.ts';

  /** プロジェクトの画像。無いか、読めない（オフラインなど）なら頭文字。 */
  let { project }: { project: Project } = $props();
  const workspace = getWorkspace();
  let src = $state<string | null>(null);

  onMount(async () => {
    src = await workspace.projectImage(project.id);
  });
</script>

<span aria-hidden="true">
  {#if src}<img {src} alt="" referrerpolicy="no-referrer" onerror={() => (src = null)} />{:else}{[...project.name][0]}{/if}
</span>

<style>
  span {
    display: grid;
    flex: none;
    place-items: center;
    overflow: hidden;
    box-sizing: border-box;
    width: 20px;
    height: 20px;
    margin-inline-end: var(--space-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-s);
    background: var(--raised);
    color: var(--muted);
    font-size: var(--text-xs);
    font-weight: 600;
    text-transform: uppercase;
  }

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
</style>
