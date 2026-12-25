<script lang="ts">
  import { onMount } from 'svelte';
  import { getFormat, getHost, getTranslate } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import Button from '../../components/Button.svelte';
  import type { Message } from '../../domain/translate.ts';
  import type { CommandLink } from '../../ports/host.ts';
  import Row from './Row.svelte';

  /** このアプリの外のターミナルでも、コマンドを使えるようにする行。 */
  const t = getTranslate();
  const format = getFormat();
  const host = getHost();
  let link = $state.raw<CommandLink | null>(null);
  let error = $state.raw<Message | null>(null);
  /** macOS がパスワードを聞いている間は、返事が来ない */
  let busy = $state(false);
  const detail = $derived.by(() => {
    if (error) return format(error.key, error.args);
    if (!link) return;
    const { path } = link;
    return link.ready ? t('settings-cli-outside-ready', { path }) : link.taken ? t('settings-cli-outside-taken', { path }) : t('settings-cli-outside-detail', { path });
  });
  onMount(() => void host.commandLink().then((now) => (link = now)));
  async function change(on: boolean) {
    busy = true;
    error = null;
    try {
      link = await host.setCommandLink(on);
    } catch (e) {
      error = toMessage(e);
    } finally {
      busy = false;
    }
  }
</script>

<Row label={t('settings-cli-outside')} {detail}>
  {#if link?.ready}
    <Button label={t('settings-cli-remove')} size="small" disabled={busy} onclick={() => change(false)} />
  {:else}
    <Button label={t('settings-cli-add')} size="small" disabled={busy || !link || link.taken} onclick={() => change(true)} />
  {/if}
</Row>
