<script lang="ts">
  import type { Status } from '../domain/layout.ts';

  /** プログラムの状態の印。label は読み上げの名前で、乗せたときの説明にもなる。大きさは、並べて使うアイコンと同じ。 */
  let { status, label, size = 13 }: { status: Status; label: string; size?: number } = $props();
</script>

<span class={status} role="img" aria-label={label} data-tooltip={label} style:width="{size}px" style:height="{size}px"></span>

<style>
  span {
    display: grid;
    flex: none;
    place-items: center;
  }

  span::before {
    box-sizing: border-box;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: currentcolor;
    content: '';
  }

  .working::before {
    border: 2px solid var(--muted);
    border-block-start-color: transparent;
    background: none;
    animation: turn 1s linear infinite;
  }

  .blocked {
    color: var(--warn);
  }

  .done {
    color: var(--done);
  }

  .error {
    color: var(--err);
  }

  @keyframes turn {
    to {
      rotate: 1turn;
    }
  }
</style>
