import type { LogoName } from './file-logos.ts';
import type { IconName } from './icons.ts';

/** ファイルの種類ごとの絵と色。色は、コードの色分けのもの（app.css）で、テーマに合う */
export type FileKind = ({ logo: LogoName } | { icon: IconName }) & { tone?: 'blue' | 'cyan' | 'green' | 'purple' | 'red' | 'yellow' };

/** 拡張子（空白区切り。小文字）ごと */
const ENDINGS: (FileKind & { endings: string })[] = [
  { logo: 'typescript', tone: 'blue', endings: 'ts mts cts' },
  { logo: 'javascript', tone: 'yellow', endings: 'js mjs cjs' },
  { logo: 'react', tone: 'cyan', endings: 'tsx jsx' },
  { logo: 'markdown', tone: 'blue', endings: 'md mdx markdown' },
  { logo: 'html5', tone: 'red', endings: 'html htm' },
  { logo: 'css', tone: 'purple', endings: 'css' },
  { logo: 'sass', tone: 'purple', endings: 'scss sass' },
  { logo: 'svelte', tone: 'red', endings: 'svelte' },
  { logo: 'vuedotjs', tone: 'green', endings: 'vue' },
  { logo: 'rust', tone: 'yellow', endings: 'rs' },
  { logo: 'python', tone: 'blue', endings: 'py pyi' },
  { logo: 'go', tone: 'cyan', endings: 'go' },
  { logo: 'ruby', tone: 'red', endings: 'rb' },
  { logo: 'php', tone: 'purple', endings: 'php' },
  { logo: 'swift', tone: 'red', endings: 'swift' },
  { logo: 'kotlin', tone: 'purple', endings: 'kt kts' },
  { logo: 'openjdk', tone: 'red', endings: 'java' },
  { logo: 'c', tone: 'blue', endings: 'c h' },
  { logo: 'cplusplus', tone: 'blue', endings: 'cpp cc cxx hpp hh' },
  { icon: 'braces', tone: 'yellow', endings: 'json jsonc json5 jsonl' },
  { icon: 'image', tone: 'green', endings: 'png jpg jpeg gif webp avif heic svg ico icns bmp tiff' },
  { icon: 'terminal', tone: 'green', endings: 'sh bash zsh fish command' },
  { icon: 'gear', endings: 'yml yaml toml ini conf cfg env plist xcconfig editorconfig' },
  { icon: 'database', tone: 'cyan', endings: 'sql db sqlite sqlite3 prisma' },
  { icon: 'table', tone: 'green', endings: 'csv tsv xls xlsx numbers' },
  { icon: 'record', tone: 'purple', endings: 'mp4 mov webm mkv' },
  { icon: 'speaker', tone: 'purple', endings: 'mp3 wav m4a flac ogg' },
  { icon: 'letter', tone: 'red', endings: 'ttf otf woff woff2' },
  { icon: 'archive', tone: 'yellow', endings: 'zip gz tgz tar xz 7z dmg' },
  { icon: 'lock', tone: 'yellow', endings: 'lock lockb pem key' },
];
/** 名前の形（小文字）で決まるもの。拡張子より先に見る */
const NAMES: [RegExp, FileKind][] = [
  [/^\.git(ignore|attributes|modules|keep|config)$|^\.mailmap$/, { logo: 'git', tone: 'red' }],
  [/^(docker|container)file(\..+)?$|\.dockerfile$|^(docker-)?compose(\..+)?\.ya?ml$|^\.dockerignore$/, { logo: 'docker', tone: 'blue' }],
  [/^(package-lock\.json|npm-shrinkwrap\.json|pnpm-lock\.yaml|go\.sum|packages\.lock\.json|package\.resolved)$/, { icon: 'lock', tone: 'yellow' }],
  [/^\.env(\..+)?$/, { icon: 'gear' }],
  [/^\.(ba|z)sh(rc|env)$|^\.(z|bash_)?profile$/, { icon: 'terminal', tone: 'green' }],
  [/^gemfile$|^rakefile$/, { logo: 'ruby', tone: 'red' }],
];
const byEnding = new Map(ENDINGS.flatMap(({ endings, ...kind }) => endings.split(' ').map((ending) => [ending, kind] as const)));

/** ファイルの名前（パスでもよい）から、種類。知らなければ null。 */
export function fileKind(path: string): FileKind | null {
  const name = path.slice(path.lastIndexOf('/') + 1).toLowerCase();
  const named = NAMES.find(([shape]) => shape.test(name));
  return named?.[1] ?? (name.includes('.') ? byEnding.get(name.slice(name.lastIndexOf('.') + 1)) : undefined) ?? null;
}
