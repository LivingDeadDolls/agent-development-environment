<script lang="ts">
  import type { Tone } from '../domain/plugin.ts';

  /** 割合の棒。ratio と、目印の場所の mark は 0〜100。読み上げには出さないので、隣に数を書く。 */
  let { ratio, mark = null, tone = null }: { ratio: number; mark?: number | null; tone?: Tone | null } = $props();
</script>

<span class={['meter', tone]} aria-hidden="true"><i style:width="{ratio}%"></i>{#if mark !== null}<b style:left="{mark}%"></b>{/if}</span>

<style>
  .meter {
    position: relative;
    display: block;
    height: 3px;
    border-radius: var(--radius-s);
    background: var(--line);
  }

  i {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: var(--focus);
  }

  .done i {
    background: var(--done);
  }

  b {
    position: absolute;
    inset-block: -2px;
    width: 1px;
    background: var(--muted);
  }

  .warning i {
    background: var(--warn);
  }

  .error i {
    background: var(--err);
  }
</style>
