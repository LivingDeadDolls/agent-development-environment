import { LanguageDescription, type LanguageSupport } from '@codemirror/language';
import { languages } from '@codemirror/language-data';
import { baseName } from '../../domain/document.ts';
import { viewerOf } from '../../domain/view.ts';

/** Markdown。GitHub の書き方（表・チェック・打ち消し）と、コードの中の色分けと、先頭の設定（front matter）も。 */
async function markdownOf(firstLine: string): Promise<LanguageSupport> {
  const { markdown, markdownLanguage } = await import('@codemirror/lang-markdown');
  const content = markdown({ base: markdownLanguage, codeLanguages: languages, completeHTMLTags: false });
  if (firstLine !== '---') return content;
  const { yamlFrontmatter } = await import('@codemirror/lang-yaml');
  return yamlFrontmatter({ content });
}

/** 表に無い名前 → 表にある言語の名前 */
const OTHERS: [pattern: RegExp, language: string][] = [
  [/\.(svelte|astro|xhtml|plist)$/i, 'HTML'],
  [/\.(zsh|bash|fish|env)$|^\.(env|zshrc|zprofile|bashrc|profile|envrc)(\.|$)|^(\.?Brewfile|PKGBUILD)$/i, 'Shell'],
  [/^(Cargo|poetry|uv|pdm)\.lock$|^\.?(taplo|rustfmt|clippy)\.toml$/i, 'TOML'],
  [/\.(jsonc|json5|webmanifest|code-workspace|ipynb)$|^\.(prettierrc|eslintrc|babelrc|swcrc)$|^(bun|deno)\.lock$/i, 'JSON'],
  [/^(Gemfile|Rakefile|Podfile|Fastfile|Vagrantfile|.*\.gemspec)$/, 'Ruby'],
  [/^(\.?(git|docker|npm|prettier|eslint)ignore|\.gitattributes|\.gitmodules|\.editorconfig|\.npmrc|.*\.(cfg|conf|service))$/i, 'Properties files'],
  [/^(justfile|\.justfile|Makefile\..*|.*\.mk)$/i, 'Shell'],
];
/** 1 行目の #! に書かれたもの → 言語の名前 */
const PROGRAMS: [pattern: RegExp, language: string][] = [
  [/\b(ba|z|da|k)?sh\b/, 'Shell'],
  [/\bpython/, 'Python'],
  [/\b(node|deno|bun)\b/, 'JavaScript'],
  [/\bruby\b/, 'Ruby'],
  [/\bperl\b/, 'Perl'],
];

/** ファイルの言語の色分け。使うものだけを読み込む。分からなければ null。 */
export async function loadLanguage(path: string, firstLine: string): Promise<LanguageSupport | null> {
  const name = baseName(path);
  if (viewerOf(name) === 'markdown') return markdownOf(firstLine).catch(() => null);
  const named = (table: typeof OTHERS, text: string) => table.find(([pattern]) => pattern.test(text))?.[1];
  const other = named(OTHERS, name) ?? (firstLine.startsWith('#!') ? named(PROGRAMS, firstLine) : undefined);
  const found = LanguageDescription.matchFilename(languages, name) ?? (other ? LanguageDescription.matchLanguageName(languages, other) : null);
  // 色が付かないだけなので、読み込めなくても知らせない
  return found?.load().catch(() => null) ?? null;
}
