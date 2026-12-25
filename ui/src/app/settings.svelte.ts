import type { Config, ConfigChange, Importable } from '../domain/config.ts';
import type { Shortcut } from '../domain/shortcut.ts';
import type { Message } from '../domain/translate.ts';
import type { ConfigPort, EnvironmentPort } from '../ports/config.ts';
import { toMessage } from './to-message.ts';

/** 設定。変えると、保存してから画面に反映する。 */
export class Settings {
  /** 描く前に load で入る */
  config = $state.raw() as Config;
  /** 標準の値。config と同じときに入り、変わらない */
  usual = {} as Config;
  /** 最後の読み書きの失敗 */
  error = $state.raw<Message | null>(null);
  /** 窓の背景の画像の URL。無いか、まだ読めていなければ null */
  background = $state.raw<string | null>(null);
  /** background を読んだときの、設定の値 */
  #image = '';
  readonly #port: ConfigPort;
  /** 頼んだ順に保存するための列 */
  #turn: Promise<void> = Promise.resolve();

  /** プロジェクトごとの環境変数。持たずに、画面が見るときに聞く */
  readonly environment: EnvironmentPort;

  constructor(port: ConfigPort, environment: EnvironmentPort) {
    this.#port = port;
    this.environment = environment;
  }

  async load(): Promise<void> {
    const { config, usual, error } = await this.#port.load();
    this.usual = usual;
    this.error = error;
    this.#use(config);
  }

  /** 設定ファイルが直接書き換えられていたら、合わせる。読めなければ、今の設定のままにする。 */
  reload(): Promise<void> {
    return this.#queue(async () => {
      const { config, error } = await this.#port.load();
      this.error = error;
      if (!error) this.#use(config);
    });
  }

  /** 設定ファイルを開く。 */
  open = (): Promise<void> => this.#queue(() => this.#port.open());

  set<S extends keyof ConfigChange>(section: S, change: ConfigChange[S]): Promise<void> {
    return this.#queue(async () => {
      this.#use(await this.#port.change({ [section]: change }));
      this.error = null;
    });
  }

  /** このプロジェクトだけの値にする。null なら、全体の設定に戻す。 */
  setOwn(project: number, key: string, value: string | number | boolean | null): Promise<void> {
    return this.#queue(async () => {
      await this.#port.setOwn(project, key, value);
      const { config, error } = await this.#port.load();
      this.error = error;
      if (!error) this.#use(config);
    });
  }

  /** ショートカットを付けられる操作と、今のキー。 */
  shortcuts = (): Promise<Shortcut[]> => this.#port.shortcuts();
  /** 空なら外し、null なら標準に戻す。付けられなければ Message で reject する。変わったことは、外からの変更と同じく届く */
  setShortcut = (id: string, keys: string | null): Promise<void> => this.#port.setShortcut(id, keys);

  /** ほかのターミナルの設定から取り込めるもの。 */
  importable = (): Promise<Importable[]> => this.#port.importable();
  /** 取り込めなければ Message で reject する */
  import = (app: string): Promise<void> => this.#port.import(app);

  /** 窓の背景にする画像を選んでもらう。 */
  chooseBackground(): Promise<void> {
    return this.#queue(async () => {
      const chosen = await this.#port.chooseBackground();
      if (!chosen) return;
      const [config, url] = chosen;
      // もう読んであるので、#use に読ませない
      this.#image = config.appearance.background_image;
      this.#use(config);
      this.background = url;
      this.error = null;
    });
  }

  /** 設定を入れ替える。背景の画像は、変わったときだけ、後から読む（大きな写真は、1 秒ほどかかる） */
  #use(config: Config): void {
    this.config = config;
    const { background_image: image } = config.appearance;
    if (this.#image === image) return;
    this.#image = image;
    const show = (url: string | null, error?: Message) => {
      // 待つ間に、ほかの画像を選んだ
      if (this.#image !== image) return;
      this.background = url;
      if (error) this.error = error;
    };
    if (!image) return show(null);
    this.#port.background().then(show, (e) => show(null, toMessage(e)));
  }

  #queue(act: () => Promise<void>): Promise<void> {
    this.#turn = this.#turn.then(act).catch((e) => void (this.error = toMessage(e)));
    return this.#turn;
  }
}
