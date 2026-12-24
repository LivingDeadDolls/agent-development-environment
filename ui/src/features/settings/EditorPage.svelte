<script lang="ts">
  import { getSettings, getTranslate } from '../../app/context.ts';
  import Switch from '../../components/Switch.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { EditorConfig } from '../../domain/config.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** 「エディター」の分類。ファイルを開いて直す画面の設定。 */
  const t = getTranslate();
  const settings = getSettings();
  const editor = $derived(settings.config.editor);
  const set = (change: Partial<EditorConfig>) => settings.set('editor', change);
</script>

<Section title={t('settings-section-save')}>
  <Row label={t('settings-autosave')} detail={t('settings-autosave-detail')}>
    <Switch label={t('settings-autosave')} checked={editor.autosave} onchange={(autosave) => void set({ autosave })} />
  </Row>
  {#if editor.autosave}
    <Row label={t('settings-autosave-delay')}>
      <ValueField
        label={t('settings-autosave-delay')}
        type="number"
        min={200}
        max={60000}
        step={100}
        unit={t('settings-unit-ms')}
        value={editor.autosave_delay}
        commit={(text) => set({ autosave_delay: text ? Math.round(Number(text)) : editor.autosave_delay })}
      />
    </Row>
  {/if}
</Section>
<Section title={t('settings-section-text')}>
  <Row label={t('settings-font')} detail={t('settings-editor-font-detail')}>
    <ValueField label={t('settings-font')} value={editor.font} placeholder={settings.config.terminal.font || t('settings-font-default')} commit={(font) => set({ font })} />
  </Row>
  <Row label={t('settings-font-size')} detail={t('settings-editor-font-detail')}>
    <ValueField
      label={t('settings-font-size')}
      type="number"
      min={8}
      max={32}
      unit={t('settings-unit-px')}
      value={editor.font_size || ''}
      placeholder={String(settings.config.terminal.font_size)}
      commit={(text) => set({ font_size: text ? Math.round(Number(text)) : 0 })}
    />
  </Row>
  <Row label={t('settings-wrap')}>
    <Switch label={t('settings-wrap')} checked={editor.wrap} onchange={(wrap) => void set({ wrap })} />
  </Row>
  <Row label={t('settings-whitespace')}>
    <Switch label={t('settings-whitespace')} checked={editor.whitespace} onchange={(whitespace) => void set({ whitespace })} />
  </Row>
</Section>
