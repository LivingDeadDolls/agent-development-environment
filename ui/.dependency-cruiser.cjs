/** 画面の依存の向き（ARCHITECTURE.md §1）。comment には直し方を書く。 */

/** 層 → 使ってよい層。src の直下に置いてよいのは App.svelte・main.ts・app.css だけ。 */
const LAYERS = {
  domain: [],
  ports: ['domain'],
  components: ['domain'],
  adapters: ['domain', 'ports'],
  app: ['domain', 'ports', 'components'],
  features: ['domain', 'ports', 'components', 'app'],
};
const FIX = {
  domain: 'domain は型と純粋関数だけ。状態や外の世界が要るなら app に置く',
  ports: 'ports は interface だけ。使う型は domain に置く',
  components: 'components は見た目だけ。要る値は props で受け取る',
  adapters: 'adapters は ports を実装するだけ。画面の都合は app に置く',
  app: 'app は画面を知らない。adapters を選ぶのは app/composition.ts だけ。ほかは ports の型で受け取る',
  features: 'features は app の状態と ports の型だけを使う。adapters を選ぶのは app/composition.ts だけ',
};
const COMPOSITION = '^src/app/composition\\.ts$';
const layer = (names) => `^src/(${names.join('|')})/`;

module.exports = {
  forbidden: [
    ...Object.entries(LAYERS).map(([name, uses]) => ({
      name: `${name}-uses-only-lower-layers`,
      comment: FIX[name],
      severity: 'error',
      from: { path: layer([name]), pathNot: COMPOSITION },
      to: { path: '^src/', pathNot: layer([name, ...uses]) },
    })),
    {
      name: 'composition-does-not-know-screens',
      comment: 'app/composition.ts は ports の実装を選ぶだけ。画面は App.svelte で組み立てる',
      severity: 'error',
      from: { path: COMPOSITION },
      to: { path: '^src/', pathNot: layer([...LAYERS.app, 'app', 'adapters']) },
    },
    {
      name: 'root-does-not-know-adapters',
      comment: 'adapters を選ぶのは app/composition.ts だけ',
      severity: 'error',
      from: { path: '^src/[^/]+$' },
      to: { path: layer(['adapters']) },
    },
    {
      name: 'every-file-is-in-a-layer',
      comment: '層のどれかに置く。新しい層が要るなら、この表と ARCHITECTURE.md §1 に足す',
      severity: 'error',
      from: { path: '^src/', pathNot: [layer(Object.keys(LAYERS)), '^src/(App\\.svelte(\\.ts)?|main\\.ts|app\\.css)$'] },
      to: {},
    },
    {
      name: 'tauri-only-in-tauri-adapters',
      comment: '@tauri-apps/* を使ってよいのは adapters/tauri だけ。ports に口を足し、adapters/tauri で実装する',
      severity: 'error',
      from: { pathNot: '^src/adapters/tauri/' },
      to: { path: '@tauri-apps/' },
    },
    {
      name: 'features-do-not-import-each-other',
      comment: '機能どうしはコマンドか app の状態でつなぐ',
      severity: 'error',
      from: { path: '^src/features/([^/]+)/' },
      to: { path: '^src/features/', pathNot: '^src/features/$1/' },
    },
    {
      name: 'no-circular',
      comment: '循環している。共通の部分を下の層に出す（自分自身の import だけは許す）',
      severity: 'error',
      from: { path: '(^src/.+)' },
      to: { circular: true, pathNot: '^$1$' },
    },
    {
      name: 'resolvable',
      comment: '読み込み先が見つからない',
      severity: 'error',
      from: {},
      to: { couldNotResolve: true },
    },
  ],
  options: {
    doNotFollow: { path: 'node_modules' },
    exclude: { path: '\\.test\\.ts$' },
    tsPreCompilationDeps: true,
    tsConfig: { fileName: 'tsconfig.json' },
    enhancedResolveOptions: { extensions: ['.ts', '.svelte', '.js', '.json'], exportsFields: ['exports'], conditionNames: ['svelte', 'import', 'browser', 'default', 'types'] },
  },
};
