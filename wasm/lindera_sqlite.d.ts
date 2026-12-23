/** The files that the extension reads, by their absolute paths. They are in memory only. */
export interface Files {
  /** Writes a file, or replaces it: the tokenizers that are made from then on read the new one. */
  write(path: string, content: string | ArrayBuffer | Uint8Array): void;

  /** Removes a file, or a directory with the files in it. */
  remove(path: string): void;

  /** The content of a file, or undefined. */
  read(path: string): Uint8Array | undefined;

  /** Tells whether a file is in the directory `path`, which is all that a directory is here. */
  isDirectory(path: string): boolean;
}

export interface LoadOptions {
  /** The extension, or its URL: `lindera_sqlite.wasm` next to this script. */
  module?: string | URL | Response | Promise<Response> | ArrayBuffer | ArrayBufferView<ArrayBuffer> | WebAssembly.Module;

  /**
   * The configuration file of the tables that have no argument `config`, which is what
   * LINDERA_CONFIG_FILE is to the native extension: `/lindera/lindera.yml`.
   */
  configFile?: string;

  /**
   * Takes the messages of the extension, such as the cause of `error in tokenizer constructor`:
   * `console.warn`.
   */
  onMessage?: (line: string) => void;
}

/**
 * Loads the extension, and registers `lindera_tokenizer` on the connections opened from then on.
 *
 * `sqlite3` is what the function `sqlite3InitModule` of `@sqlite.org/sqlite-wasm` resolves to.
 */
export function loadLindera(sqlite3: { readonly wasm: object }, options?: LoadOptions): Promise<Files>;
