/** 動いているサーバー（待ち受けているポート）。形は crates/app-core/src/commands/servers.rs と同じ */
export interface Server {
  port: number;
  command: string;
  /** 動かしたタブ（`<タスク>.<ペイン>`）。このアプリの外のものなら null */
  tab: string | null;
  url: string;
  /** ほかの機器からも接続できる */
  shared: boolean;
  /** 同じポートのものがいくつもあるときに、見分けるもの */
  pid: number;
}

/** 失敗したら Message で reject する */
export interface ServerPort {
  /** ポートの番号の順 */
  list(): Promise<Server[]>;
  /** タスク task のタブで開いて、見せる */
  open(server: Server, task: number): Promise<void>;
  /** 既定のブラウザで開く */
  openOutside(server: Server): Promise<void>;
  /** 終了させて、ポートが空くまで待つ。ほかのアプリのものでも終了させる */
  stop(server: Server): Promise<void>;
}
