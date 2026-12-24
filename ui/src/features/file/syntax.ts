import { HighlightStyle, syntaxHighlighting } from '@codemirror/language';
import type { Extension } from '@codemirror/state';
import { EditorView } from '@codemirror/view';
import { tags } from '@lezer/highlight';

/** 画面の色。値は app.css の変数だけを使う（テーマを変えると、開いているものも替わる）。背景は、ペインが塗ってある */
const theme = EditorView.theme({
  '&': { flex: '1', minHeight: '0', color: 'var(--fg)' },
  '&.cm-focused': { outline: 'none' },
  '.cm-scroller': { lineHeight: '1.5' },
  '.cm-content': { caretColor: 'var(--fg)' },
  '.cm-cursor, .cm-dropCursor': { borderLeftColor: 'var(--fg)' },
  '.cm-gutters': { border: '0', background: 'var(--panel-veil)', color: 'var(--muted)' },
  '.cm-lineNumbers .cm-gutterElement': { paddingInline: 'var(--space-3) var(--space-1)' },
  '.cm-activeLineGutter': { background: 'none', color: 'var(--fg)' },
  '.cm-activeLine': { background: 'color-mix(in srgb, var(--raised) 45%, transparent)' },
  '&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground': { background: 'color-mix(in srgb, var(--fg) 18%, transparent)' },
  '.cm-selectionMatch': { background: 'color-mix(in srgb, var(--fg) 10%, transparent)' },
  '.cm-searchMatch': { background: 'var(--match)' },
  '.cm-searchMatch-selected': { background: 'var(--match-current)' },
  '&.cm-focused .cm-matchingBracket': { background: 'color-mix(in srgb, var(--fg) 14%, transparent)' },
  '&.cm-focused .cm-nonmatchingBracket': { color: 'var(--err)' },
  '.cm-foldPlaceholder': { border: '0', background: 'var(--raised)', color: 'var(--muted)' },
  '.cm-specialChar': { color: 'var(--err)' },
  // 違いを見せるとき。色は、差分の画面と同じ
  '&.cm-merge-b .cm-changedLine, .cm-inlineChangedLine': { background: 'color-mix(in srgb, var(--added) 14%, transparent)' },
  '&.cm-merge-b .cm-changedText': { background: 'color-mix(in srgb, var(--added) 30%, transparent)' },
  '.cm-deletedChunk': { background: 'color-mix(in srgb, var(--deleted) 12%, transparent)' },
  '&.cm-merge-b .cm-deletedChunk .cm-deletedText': { background: 'color-mix(in srgb, var(--deleted) 30%, transparent)' },
  '&.cm-merge-b .cm-changedLineGutter': { background: 'var(--added)' },
  '&.cm-merge-b .cm-deletedLineGutter': { background: 'var(--deleted)' },
  '.cm-deletedChunk button': { border: '1px solid var(--line)', borderRadius: 'var(--radius-s)', padding: '0 6px', background: 'var(--panel)', color: 'var(--fg)', fontSize: 'var(--text-s)' },
  '.cm-panels': { background: 'none', color: 'var(--fg)' },
  '.cm-panels-top': { border: '0' },
});

const syntax = HighlightStyle.define([
  { tag: [tags.keyword, tags.modifier, tags.operatorKeyword, tags.controlKeyword], color: 'var(--syntax-keyword)' },
  { tag: [tags.string, tags.special(tags.string), tags.regexp, tags.character, tags.attributeValue], color: 'var(--syntax-string)' },
  { tag: [tags.number, tags.bool, tags.null, tags.atom, tags.unit, tags.color], color: 'var(--syntax-constant)' },
  { tag: [tags.function(tags.variableName), tags.function(tags.propertyName), tags.macroName], color: 'var(--syntax-function)' },
  { tag: [tags.typeName, tags.className, tags.namespace, tags.tagName], color: 'var(--syntax-type)' },
  { tag: [tags.propertyName, tags.attributeName, tags.labelName, tags.definition(tags.propertyName)], color: 'var(--syntax-property)' },
  { tag: [tags.comment, tags.meta, tags.processingInstruction, tags.contentSeparator], color: 'var(--muted)' },
  { tag: tags.heading, color: 'var(--syntax-function)', fontWeight: '600' },
  { tag: tags.strong, fontWeight: '600' },
  { tag: tags.emphasis, fontStyle: 'italic' },
  { tag: tags.strikethrough, textDecoration: 'line-through' },
  { tag: [tags.link, tags.url], color: 'var(--syntax-string)', textDecoration: 'underline' },
  { tag: tags.monospace, color: 'var(--syntax-string)' },
  { tag: tags.inserted, color: 'var(--done)' },
  { tag: [tags.deleted, tags.invalid], color: 'var(--err)' },
]);

export const colors: Extension = [theme, syntaxHighlighting(syntax)];
