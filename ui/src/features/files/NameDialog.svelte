<script lang="ts" module>
  import type { Row } from '../../domain/files.ts';

  /** 付ける名前。into は作る所のフォルダ（空なら一番上） */
  export type Naming = { row: Row } | { folder: boolean; into: string };
</script>

<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { getAttempt, getTranslate } from '../../app/context.ts';
  import Dialog from '../../components/Dialog.svelte';
  import TextField from '../../components/TextField.svelte';
  import { baseName, folderOf } from '../../domain/document.ts';
  import type { Operations } from './operations.ts';

  /** 新しいファイル・新しいフォルダ・名前の変更。名前に / を入れると、途中のフォルダも作る。 */
  let { naming, operations, onClose }: { naming: Naming; operations: Operations; onClose: () => void } = $props();
  const t = getTranslate();
  const attempt = getAttempt();
  const { row, folder, into } = untrack(() => ('row' in naming ? { row: naming.row, folder: naming.row.folder, into: folderOf(naming.row.path) } : { row: null, folder: naming.folder, into: naming.into }));
  const before = row ? baseName(row.path) : '';
  let name = $state(before);
  let form: HTMLDivElement;
  // 拡張子は、そのまま残せるように（Dialog は、全部を選ぶ）
  onMount(() => {
    const dot = before.lastIndexOf('.');
    if (!folder && dot > 0) form.querySelector('input')?.setSelectionRange(0, dot);
  });
  const run = () => {
    const path = [into, name].filter(Boolean).join('/');
    return attempt(() => (row ? operations.rename(row.path, path) : operations.create(path, folder)));
  };
  // 空の名前と、/ で始まる・終わるものは、作れない
  const usable = $derived(name.split('/').every((part) => part.trim()) && name !== before);
</script>

<Dialog
  title={row ? t('file-rename-title') : folder ? t('folder-new-title') : t('file-new-title')}
  submit={row ? t('file-rename-submit') : t('file-new-submit')}
  cancel={t('dialog-cancel')}
  disabled={!usable}
  {run}
  {onClose}
>
  <div bind:this={form}><TextField label={into ? t('file-name-in', { folder: into }) : t('file-name')} bind:value={name} required /></div>
</Dialog>
