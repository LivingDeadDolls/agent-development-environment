<script lang="ts">
  import { getSettings, getTranslate } from '../../app/context.ts';
  import SelectField from '../../components/SelectField.svelte';
  import Switch from '../../components/Switch.svelte';
  import ValueField from '../../components/ValueField.svelte';
  import type { EditorConfig } from '../../domain/config.ts';
  import Row from './Row.svelte';
  import Section from './Section.svelte';

  /** 「エディター」の分類。ファイルを開いて直す画面の設定。 */
  const t = getTranslate();
  const settings = getSettings();
  const editor = $derived(settings.config.editor);
  const files = $derived(settings.config.files);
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
  <Row label={t('settings-final-newline')}>
    <Switch label={t('settings-final-newline')} checked={editor.final_newline} onchange={(final_newline) => void set({ final_newline })} />
  </Row>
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
  <Row label={t('settings-markdown')}>
    <SelectField
      inline
      label={t('settings-markdown')}
      bind:value={() => editor.markdown, (markdown) => void set({ markdown })}
      options={[
        { value: 'rich', label: t('view-rich') },
        { value: 'source', label: t('view-source') },
        { value: 'both', label: t('view-both') },
        { value: 'view', label: t('view-view') },
      ]}
    />
  </Row>
  <Row label={t('settings-minimap')}>
    <Switch label={t('settings-minimap')} checked={editor.minimap} onchange={(minimap) => void set({ minimap })} />
  </Row>
  <Row label={t('settings-vim')}>
    <Switch label={t('settings-vim')} checked={editor.vim} onchange={(vim) => void set({ vim })} />
  </Row>
  <Row label={t('settings-whitespace')}>
    <Switch label={t('settings-whitespace')} checked={editor.whitespace} onchange={(whitespace) => void set({ whitespace })} />
  </Row>
</Section>
<Section title={t('settings-section-files')}>
  <Row label={t('file-show-hidden')}>
    <Switch label={t('file-show-hidden')} checked={files.hidden} onchange={(hidden) => void settings.set('files', { hidden })} />
  </Row>
  <Row label={t('file-show-ignored')}>
    <Switch label={t('file-show-ignored')} checked={files.ignored} onchange={(ignored) => void settings.set('files', { ignored })} />
  </Row>
</Section>
