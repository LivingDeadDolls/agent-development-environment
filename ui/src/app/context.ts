import { createContext } from 'svelte';
import type { Format, Translate } from '../domain/translate.ts';
import type { TerminalPort } from '../ports/terminal.ts';
import type { Workspace } from './workspace.svelte.ts';

export const [getTranslate, setTranslate] = createContext<Translate>();
/** 外から届いた文（Message）を引く口 */
export const [getFormat, setFormat] = createContext<Format>();
export const [getWorkspace, setWorkspace] = createContext<Workspace>();
export const [getTerminals, setTerminals] = createContext<TerminalPort>();
