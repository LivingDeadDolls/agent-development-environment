import { files, finish, readRust, uiStrings } from './repo.mjs';
import { agentNames, frozenText, japanese, visibleText } from './text.mjs';

const strings = [...readRust().strings, ...uiStrings()];
const visible = files(/\.(svelte|html)$/).flatMap(({ path, text }) => [...visibleText(path, text), ...frozenText(path, text)]);
// 同梱のプラグインが動かすコマンド
const agents = files(/^plugins\/[^/]+\/plugin\.toml$/).flatMap(({ text }) => [...(text.match(/^programs = \[(.*)\]/m)?.[1] ?? '').matchAll(/"(.+?)"/g)].map(([, name]) => name));
// 見える属性に書いた日本語は、両方で見つかる
finish([...new Set([...visible, ...japanese(strings)]), ...agentNames(strings, agents)]);
