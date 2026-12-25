import { HighlightStyle } from '@codemirror/language';
import { tags } from '@lezer/highlight';

/** コードの色分け（ファイルの画面と、差分）。値は app.css の変数だけを使う */
export const syntax = HighlightStyle.define([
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
