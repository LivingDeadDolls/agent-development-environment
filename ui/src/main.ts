import { mount } from 'svelte';
import App from './App.svelte';
import { changes, chats, diffs, documents, files, host, layouts, pages, panel, plugins, projects, quicks, readings, servers, reviews, searches, settings, terminals, updates, words, workspace } from './app/composition.ts';
import { logErrors } from './app/log-errors.ts';
import './app.css';

logErrors(host);
// 読み終える前に描くと、「プロジェクトはまだありません」が一瞬出る。失敗したら、理由を画面に出す
await Promise.all([words.load(), workspace.load(), settings.load(), panel.load()]);
const plugged = plugins.load();
const { light_theme, dark_theme } = settings.config.appearance;
// 配色を選んでいるときだけ待つ（標準の色が一瞬出ないように）。ほかは、遅れても、メニューが後から出るだけ
if (light_theme || dark_theme) await plugged.catch((error) => void host.logError(JSON.stringify(error)));

mount(App, { target: document.getElementById('app')!, props: { app: { format: words.format, words, workspace, projects, settings, plugins, pages, files, documents, searches, changes, diffs, reviews, panel, updates, readings, quicks, layouts, terminals, servers, chats, host } } });
