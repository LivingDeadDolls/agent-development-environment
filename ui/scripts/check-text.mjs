import { files, finish, readRust, uiStrings } from './repo.mjs';
import { agentNames, frozenText, japanese, visibleText } from './text.mjs';

const { strings: rust, programs } = readRust();
const strings = [...rust, ...uiStrings()];
const visible = files(/\.(svelte|html)$/).flatMap(({ path, text }) => [...visibleText(path, text), ...frozenText(path, text)]);
// 見える属性に書いた日本語は、両方で見つかる
finish([...new Set([...visible, ...japanese(strings)]), ...agentNames(strings, programs)]);
