import { mount } from 'svelte';
import App from './App.svelte';
import { host } from './app/composition.ts';
import { createFormat, type Translate } from './domain/translate.ts';
import './app.css';

const layers = await host.messageLayers();
const t = createFormat(layers) as Translate;
document.documentElement.lang = layers[0].locale;

mount(App, { target: document.getElementById('app')!, props: { t } });
