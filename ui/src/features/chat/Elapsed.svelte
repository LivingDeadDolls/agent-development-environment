<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import { everySecond } from '../../app/every-second.ts';

  /** 始めてからの時間。1 秒ごとに進む。読み上げでは、進むたびに言わない。 */
  let { since }: { since: number } = $props();
  const t = getTranslate();
  let now = $state(Date.now());
  $effect(() => everySecond(async () => void (now = Date.now())));
  const seconds = $derived(Math.max(0, Math.floor(now / 1000 - since)));
</script>

<span aria-hidden="true">{t('chat-took', { minutes: Math.floor(seconds / 60), seconds: seconds % 60 })}</span>

<style>
  span {
    flex: none;
    font-variant-numeric: tabular-nums;
  }
</style>
