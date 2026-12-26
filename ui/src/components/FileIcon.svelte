<script lang="ts">
  import { fileKind } from './file-kinds.ts';
  import { logos } from './file-logos.ts';
  import Icon from './Icon.svelte';

  /** ファイルの種類の絵。name は、名前かパス。知らない種類は、紙の絵にする。 */
  let { name, size = 13 }: { name: string; size?: number } = $props();
  const kind = $derived(fileKind(name));
</script>

<span class={kind?.tone}>
  {#if kind && 'logo' in kind}
    <!-- 塗りつぶすので、線の絵と同じ大きさに見えるように、まわりを空ける -->
    <svg viewBox="-2 -2 28 28" width={size} height={size} fill="currentColor" aria-hidden="true"><path d={logos[kind.logo]} /></svg>
  {:else}
    <Icon name={kind?.icon ?? 'file'} {size} />
  {/if}
</span>

<style>
  span {
    display: grid;
    flex: none;
    place-items: center;
  }

  .blue {
    color: var(--syntax-function);
  }

  .cyan {
    color: var(--syntax-type);
  }

  .green {
    color: var(--syntax-string);
  }

  .purple {
    color: var(--syntax-keyword);
  }

  .red {
    color: var(--err);
  }

  .yellow {
    color: var(--syntax-constant);
  }
</style>
