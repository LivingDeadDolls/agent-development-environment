import { mount } from 'svelte';
import App from './App.svelte';
import { host, layouts, terminals, workspace } from './app/composition.ts';
import { logErrors } from './app/log-errors.ts';
import { createFormat } from './domain/translate.ts';
import './app.css';

logErrors(host);
const layers = await host.messageLayers();
document.documentElement.lang = layers[0].locale;
// 読み終える前に描くと、「プロジェクトはまだありません」が一瞬出る。失敗したら、理由を画面に出す
await workspace.load();

mount(App, { target: document.getElementById('app')!, props: { app: { format: createFormat(layers), workspace, layouts, terminals, host } } });
