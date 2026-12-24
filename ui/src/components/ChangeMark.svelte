<script lang="ts">
  import type { Area, Kind } from '../domain/changes.ts';

  /** ファイルがどう変わったかの、1 文字の印（git の文字に合わせる）。label は、乗せたときの説明。 */
  let { area, kind, label }: { area: Area; kind: Kind; label: string } = $props();
  const LETTERS = { added: 'A', changed: 'M', deleted: 'D', renamed: 'R', copied: 'C', retyped: 'T' };
  const letter = $derived(area === 'conflicted' ? '!' : area === 'untracked' ? 'U' : LETTERS[kind]);
</script>

<!-- 文字は git の決まりで、訳さない。読み上げは、行の名前に入れる -->
<span class={[area, kind]} data-letter={letter} data-tooltip={label} aria-hidden="true"></span>

<style>
  span {
    flex: none;
    width: 12px;
    color: var(--warn);
    font-size: var(--text-s);
    font-weight: 600;
    text-align: center;
  }

  span::before {
    content: attr(data-letter);
  }

  .added,
  .renamed,
  .copied {
    color: var(--added);
  }

  .deleted,
  .conflicted {
    color: var(--deleted);
  }
</style>
