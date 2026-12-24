import { mount } from 'svelte';
import App from './App.svelte';
import { files, host, layouts, panel, plugins, settings, terminals, workspace } from './app/composition.ts';
import { logErrors } from './app/log-errors.ts';
import { createFormat } from './domain/translate.ts';
import './app.css';

logErrors(host);
const layers = await host.messageLayers();
document.documentElement.lang = layers[0].locale;
// 読み終える前に描くと、「プロジェクトはまだありません」が一瞬出る。失敗したら、理由を画面に出す
await Promise.all([workspace.load(), settings.load(), panel.load()]);
const plugged = plugins.load();
const { light_theme, dark_theme } = settings.config.appearance;
// 配色を選んでいるときだけ待つ（標準の色が一瞬出ないように）。ほかは、遅れても、メニューが後から出るだけ
if (light_theme || dark_theme) await plugged.catch((error) => void host.logError(JSON.stringify(error)));

mount(App, { target: document.getElementById('app')!, props: { app: { format: createFormat(layers), workspace, settings, plugins, files, panel, layouts, terminals, host } } });
