/** 新しい版を探して、入れ替える口。 */
export interface UpdatePort {
  /** 確かめられるビルドか。自分でビルドしたものは、配布先を知らない */
  possible(): Promise<boolean>;
  /** 今より新しい版。無ければ null。確かめられなければ Message で reject する */
  check(): Promise<string | null>;
  /**
   * 見つけた版をダウンロードして入れ替え、アプリを開き直す。progress には、済んだ割合（%）が届く。
   * 失敗したら Message で reject する（今のアプリのまま）
   */
  install(progress: (percent: number) => void): Promise<void>;
  /** ダウンロードをやめる。install は、何もせずに終わる */
  cancel(): void;
}
