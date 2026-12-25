<script lang="ts">
  import type { LinkPreview } from '../domain/page.ts';

  /** リンクの先のページの、題と説明と画像。 */
  let { page }: { page: LinkPreview } = $props();
</script>

<div>
  {#if page.image}<img src={page.image} alt="" />{/if}
  <b>{page.title}</b>
  {#if page.detail}<p>{page.detail}</p>{/if}
</div>

<style>
  div {
    display: grid;
    gap: var(--space-1);
    box-sizing: border-box;
    width: 280px;
    max-width: 100%;
    padding: var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-l);
    background: var(--raised);
    box-shadow: var(--shadow-float);
    font-size: var(--text-m);
    line-height: 1.5;
    pointer-events: none;
  }

  img {
    width: 100%;
    max-height: 140px;
    border-radius: var(--radius-s);
    object-fit: cover;
  }

  b,
  p {
    display: -webkit-box;
    overflow: hidden;
    margin: 0;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2; line-clamp: 2;
    overflow-wrap: anywhere;
  }

  b {
    font-weight: 600;
  }

  p {
    color: var(--muted);
    font-size: var(--text-s);
    -webkit-line-clamp: 3; line-clamp: 3;
  }
</style>
