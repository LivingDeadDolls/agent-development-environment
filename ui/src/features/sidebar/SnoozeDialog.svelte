<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import TextField from '../../components/TextField.svelte';
  import { fromField, snoozeTimes, toField } from '../../domain/snooze.ts';

  /** スヌーズを終える日時を決める。初めは、明日の朝。 */
  let { onSnooze, onClose }: { onSnooze: (until: number) => void; onClose: () => void } = $props();
  const t = getTranslate();
  const now = Math.floor(Date.now() / 1000);
  let time = $state(toField(snoozeTimes(new Date()).find(({ key }) => key === 'task-snooze-tomorrow')?.at ?? now));
  const until = $derived(fromField(time));
</script>

<Dialog
  title={t('task-snooze-title')}
  submit={t('task-snooze')}
  cancel={t('dialog-cancel')}
  disabled={until === null || until <= now}
  run={async () => {
    if (until !== null) onSnooze(until);
    return null;
  }}
  {onClose}
>
  <TextField label={t('task-snooze-time')} type="datetime-local" min={toField(now)} bind:value={time} required />
</Dialog>
