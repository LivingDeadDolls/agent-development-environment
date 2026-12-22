import { createContext } from 'svelte';
import type { Translate } from '../domain/translate.ts';

export const [getTranslate, setTranslate] = createContext<Translate>();
