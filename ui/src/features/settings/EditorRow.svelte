<script lang="ts">
  import { onMount } from 'svelte';
  import { getSettings, getTranslate } from '../../app/context.ts';
  import SelectField from '../../components/SelectField.svelte';
  import Row from './Row.svelte';

  /** ターミナルに出たファイルを開くアプリ。選べるのは、この Mac にあるものだけ。 */
  const t = getTranslate();
  const settings = getSettings();
  let editors = $state.raw<[value: string, name: string][]>([]);
  onMount(async () => void (editors = await settings.editors()));
  /** 設定に書く、既定のアプリ（crates/app-core/src/files.rs） */
  const DEFAULT_APP = 'default';
  const now = $derived(settings.config.general.editor);
  const options = $derived([
    { value: '', label: t('settings-editor-inside') },
    { value: DEFAULT_APP, label: t('settings-editor-default') },
    ...editors.map(([value, label]) => ({ value, label })),
    // 調べ終わるまでと、選んだものが無くなったときも、選んである値を見せる
    ...(now && now !== DEFAULT_APP && !editors.some(([value]) => value === now) ? [{ value: now, label: now }] : []),
  ]);
</script>

<Row label={t('settings-editor')} detail={t('settings-editor-detail')}>
  <SelectField inline label={t('settings-editor')} bind:value={() => now, (editor) => void settings.set('general', { editor })} {options} />
</Row>
