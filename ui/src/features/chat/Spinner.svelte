<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import StatusMark from '../../components/StatusMark.svelte';

  /** 進んでいる印。 */
  const t = getTranslate();
</script>

<StatusMark status="working" label={t('tab-working')} size={13} />
