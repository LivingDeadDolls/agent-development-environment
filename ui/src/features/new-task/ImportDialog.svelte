<script lang="ts">
  import { getFormat, getPlugins, getTranslate } from '../../app/context.ts';
  import { toMessage } from '../../app/to-message.ts';
  import type { IconName } from '../../components/icons.ts';
  import PickDialog from '../../components/PickDialog.svelte';
  import type { Importable } from '../../domain/plugin.ts';
  import type { Message } from '../../domain/translate.ts';

  /** 新しいタスクの元にするもの（Issue など）を、プラグインに探してもらって、1 つ選ぶ。 */
  interface Props {
    project: number;
    plugin: string;
    icon: IconName | { image: string };
    onPick: (one: Importable) => void;
    onClose: () => void;
  }
  let { project, plugin, icon, onPick, onClose }: Props = $props();
  const t = getTranslate();
  const format = getFormat();
  const { port } = getPlugins();

  let typed = $state('');
  let found = $state.raw<Importable[]>([]);
  let failed = $state.raw<Message | null>(null);
  /** 出しているものの、元の言葉。まだ何も届いていなければ null */
  let answered = $state<string | null>(null);
  const words = $derived(typed.trim());
  $effect(() => {
    const asked = words;
    let current = true;
    const ask = async () => {
      const [next, problem] = await port.importables(project, plugin, asked).then(
        (all) => [all, null] as const,
        (e) => [[] as Importable[], toMessage(e)] as const,
      );
      if (current) [found, failed, answered] = [next, problem, asked];
    };
    // 1 文字ごとに聞かない
    const timer = setTimeout(() => void ask(), asked ? 300 : 0);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  });
  const stale = $derived(answered !== words);
  const none = $derived(stale ? t('task-import-loading') : failed ? format(failed.key, failed.args) : t('task-import-none'));
</script>

<PickDialog
  label={t('task-import-search')}
  bind:value={typed}
  groups={found.length ? [{ title: '', rows: found.map((one) => ({ id: one.value, label: one.title, detail: one.label, icon, one })) }] : []}
  {none}
  {stale}
  onPick={({ one }) => onPick(one)}
  {onClose}
/>
