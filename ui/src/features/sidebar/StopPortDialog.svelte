<script lang="ts">
  import { getAttempt, getTranslate, getWorkspace } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import type { Port } from '../../domain/workspace.ts';

  /** ポートを開いているプロセスを終わらせてよいかの確認。 */
  let { port, onClose }: { port: Port; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const workspace = getWorkspace();
</script>

<Dialog title={t('port-stop-title', { program: port.program, port: port.port })} submit={t('port-stop-submit')} cancel={t('dialog-cancel')} danger run={() => attempt(() => workspace.stopPort(port))} {onClose}>
  {t('port-stop-detail')}
</Dialog>
