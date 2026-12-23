// Loads lindera_sqlite.wasm, the extension lindera-sqlite, into SQLite WASM, the official build of
// SQLite for WebAssembly (https://sqlite.org/wasm), which has no sqlite3_load_extension.
//
// The extension is a side module of Emscripten: it has no memory and no function table of its own,
// and takes those of SQLite WASM, with the functions of SQLite and the allocator. The rest of the C
// library that it needs, for files above all, is in this script.

/** The numbers of the errors, as in the C library of Emscripten. */
const ERRNO = { EBADF: 8, EINVAL: 28, EISDIR: 31, ENOENT: 44, ENOMEM: 48, EROFS: 69 };

/** The configuration file of the tables that name none. */
const CONFIG_FILE = '/lindera/lindera.yml';

/** The size of a page of memory. A mapping starts at a multiple of it, as its user relies on. */
const PAGE_SIZE = 65536;

/** The stack of the extension, apart from the one of SQLite WASM, which does not export it. */
const STACK_SIZE = 1 << 20;

const loaded = new WeakSet();

/**
 * Loads the extension, and registers `lindera_tokenizer` on the connections opened from then on.
 *
 * @param {object} sqlite3 What the function `sqlite3InitModule` of SQLite WASM resolves to.
 * @param {object} [options]
 * @param {string | URL | Response | Promise<Response> | BufferSource | WebAssembly.Module}
 *   [options.module] The extension, or its URL: `lindera_sqlite.wasm` next to this script.
 * @param {string} [options.configFile] The configuration file of the tables that have no argument
 *   `config`, which is what LINDERA_CONFIG_FILE is to the native extension.
 * @param {(line: string) => void} [options.onMessage] Takes the messages of the extension, such as
 *   the cause of `error in tokenizer constructor`: `console.warn`.
 * @returns {Promise<Files>} The files that the extension reads.
 */
export async function loadLindera(sqlite3, options = {}) {
  const {
    module = new URL('lindera_sqlite.wasm', import.meta.url),
    configFile = CONFIG_FILE,
    onMessage = (line) => console.warn(line),
  } = options;
  if (loaded.has(sqlite3)) throw new Error('lindera_sqlite is loaded already');
  const compiled = await compile(module);
  if (loaded.has(sqlite3)) throw new Error('lindera_sqlite is loaded already');

  const memory = new Memory(sqlite3.wasm);
  const files = new Files();
  const library = cLibrary(memory, files, configFile, onMessage);
  const { exports } = await instantiate(compiled, sqlite3.wasm, memory, library);
  const code = exports.lindera_sqlite_wasm_init();
  if (code !== 0) throw new Error(`cannot register lindera_tokenizer: SQLite error ${code}`);
  loaded.add(sqlite3);
  return files;
}

/** The files that the extension reads, by their absolute paths. They are in memory only. */
class Files {
  #contents = new Map();

  /** Writes a file, or replaces it: the tokenizers that are made from then on read the new one. */
  write(path, content) {
    if (!path.startsWith('/')) throw new Error(`not an absolute path: ${path}`);
    const bytes = typeof content === 'string' ? new TextEncoder().encode(content) : content;
    this.#contents.set(path, bytes instanceof ArrayBuffer ? new Uint8Array(bytes) : bytes);
  }

  /** Removes a file, or a directory with the files in it. */
  remove(path) {
    for (const name of this.#contents.keys()) {
      if (name === path || name.startsWith(directory(path))) this.#contents.delete(name);
    }
  }

  /** The content of a file, or undefined. */
  read(path) {
    return this.#contents.get(path);
  }

  /** Tells whether a file is in the directory `path`, which is all that a directory is here. */
  isDirectory(path) {
    return [...this.#contents.keys()].some((name) => name.startsWith(directory(path)));
  }
}

const directory = (path) => (path.endsWith('/') ? path : `${path}/`);

async function compile(source) {
  if (source instanceof WebAssembly.Module) return source;
  if (source instanceof ArrayBuffer || ArrayBuffer.isView(source)) return WebAssembly.compile(source);
  const response = await (typeof source === 'string' || source instanceof URL ? fetch(source) : source);
  if (!response.ok) throw new Error(`cannot download ${response.url}: ${response.status}`);
  // compileStreaming needs a server that gives the type application/wasm.
  return WebAssembly.compile(await response.arrayBuffer());
}

/** The memory of SQLite WASM, whose buffer changes as it grows. */
class Memory {
  constructor(wasm) {
    const pointer = wasm.alloc(1);
    wasm.dealloc(pointer);
    if (typeof pointer !== 'number') throw new Error('SQLite WASM of 64 bits is not supported');
    this.wasm = wasm;
    this.exports = wasm.exports;
    for (const name of ['malloc', 'free', 'realloc', 'emscripten_builtin_memalign']) {
      if (!this.exports[name]) throw new Error(`this SQLite WASM does not export ${name}`);
    }
  }

  get bytes() {
    return this.wasm.heap8u();
  }

  get view() {
    const { buffer } = this.bytes;
    return new DataView(buffer);
  }

  /** Allocates memory for as long as the page lives, or throws. */
  allocate(size, align = 16) {
    const pointer = this.exports.emscripten_builtin_memalign(align, size);
    if (pointer === 0) throw new Error('SQLite WASM is out of memory');
    this.bytes.fill(0, pointer, pointer + size);
    return pointer;
  }

  allocateString(text) {
    const bytes = new TextEncoder().encode(`${text}\0`);
    const pointer = this.allocate(bytes.length);
    this.bytes.set(bytes, pointer);
    return pointer;
  }

  text(pointer, length) {
    return new TextDecoder().decode(this.bytes.slice(pointer, pointer + length));
  }

  string(pointer) {
    return this.text(pointer, this.bytes.indexOf(0, pointer) - pointer);
  }
}

/**
 * Makes an instance of a side module, as the dynamic linker of Emscripten does
 * (https://github.com/WebAssembly/tool-conventions/blob/main/DynamicLinking.md).
 */
async function instantiate(module, wasm, memory, library) {
  const table = wasm.functionTable();
  const { memorySize, memoryAlign, tableSize } = needs(module);
  const memoryBase = memory.allocate(memorySize, Math.max(memoryAlign, 16));
  const stack = memory.allocate(STACK_SIZE);
  const global = (value, mutable) => new WebAssembly.Global({ value: 'i32', mutable }, value);
  const linker = {
    memory: wasm.memory ?? wasm.exports.memory,
    __indirect_function_table: table,
    __memory_base: global(memoryBase, false),
    __table_base: global(table.grow(tableSize), false),
    __stack_pointer: global(stack + STACK_SIZE, true),
  };

  // The addresses of the functions and of the data of the module itself, which it reads from
  // globals. They are known only when the instance is there.
  const addresses = [];
  const imports = { env: {}, 'GOT.func': {}, 'GOT.mem': {} };
  for (const { module: space, name, kind } of WebAssembly.Module.imports(module)) {
    if (space === 'env') {
      const threads = name.startsWith('pthread_') ? () => 0 : undefined;
      const value = linker[name] ?? wasm.exports[name] ?? library[name] ?? threads;
      if (value === undefined) throw new Error(`lindera_sqlite.wasm needs the ${kind} ${name}`);
      imports.env[name] = value;
    } else {
      const address = global(0, true);
      imports[space][name] = address;
      addresses.push({ space, name, address });
    }
  }

  const instance = await WebAssembly.instantiate(module, imports);
  for (const { space, name, address } of addresses) {
    const symbol = instance.exports[name] ?? wasm.exports[name];
    if (symbol === undefined) throw new Error(`lindera_sqlite.wasm needs the address of ${name}`);
    if (space === 'GOT.func') {
      address.value = table.grow(1);
      table.set(address.value, symbol);
    } else {
      address.value = memoryBase + symbol.value;
    }
  }
  instance.exports.__wasm_apply_data_relocs?.();
  instance.exports.__wasm_call_ctors?.();
  return instance;
}

/** Reads the memory and the table that a side module needs, from its section `dylink.0`. */
function needs(module) {
  const [section] = WebAssembly.Module.customSections(module, 'dylink.0');
  if (!section) throw new Error('lindera_sqlite.wasm is not a side module');
  const bytes = new Uint8Array(section);
  let at = 0;
  const number = () => {
    let value = 0;
    for (let shift = 0; ; shift += 7) {
      const byte = bytes[at++];
      value += (byte & 0x7f) * 2 ** shift;
      if (byte < 0x80) return value;
    }
  };
  const MEMORY_INFO = 1;
  while (at < bytes.length) {
    const type = bytes[at++];
    const end = number() + at;
    if (type === MEMORY_INFO) {
      return { memorySize: number(), memoryAlign: 2 ** number(), tableSize: number() };
    }
    at = end;
  }
  throw new Error('lindera_sqlite.wasm does not say what memory it needs');
}

/** The functions of the C library that the extension calls and SQLite WASM does not export. */
function cLibrary(memory, files, configFile, onMessage) {
  const errno = memory.allocate(4);
  const variables = new Map([['LINDERA_CONFIG_FILE', memory.allocateString(configFile)]]);
  const fail = (code, result = -1) => {
    memory.view.setInt32(errno, code, true);
    return result;
  };

  /** The open files, by descriptor, from after those of the standard streams. */
  const descriptors = new Map();
  let nextDescriptor = 3;

  /** The contents that are mapped into the memory. */
  const mappings = new Map();

  let message = '';
  const write = (pointer, length) => {
    const lines = (message + memory.text(pointer, length)).split('\n');
    message = lines.pop();
    lines.forEach((line) => onMessage(line));
    return length;
  };

  /** Fills the struct stat of Emscripten: its type and its size are what Lindera and Rust read. */
  const stat = (path, pointer) => {
    const content = files.read(path);
    if (!content && !files.isDirectory(path)) return fail(ERRNO.ENOENT);
    memory.bytes.fill(0, pointer, pointer + 96);
    memory.view.setUint32(pointer + 4, content ? 0o100444 : 0o040555, true);
    memory.view.setBigInt64(pointer + 24, BigInt(content?.length ?? 0), true);
    return 0;
  };

  return {
    // Files, which the extension only reads.
    open(pathPointer, flags) {
      const path = memory.string(pathPointer);
      if ((flags & 3) !== 0) return fail(ERRNO.EROFS);
      const content = files.read(path);
      if (!content) return fail(files.isDirectory(path) ? ERRNO.EISDIR : ERRNO.ENOENT);
      descriptors.set(nextDescriptor, { path, content, position: 0 });
      return nextDescriptor++;
    },
    close: (descriptor) => (descriptors.delete(descriptor) ? 0 : fail(ERRNO.EBADF)),
    stat: (path, pointer) => stat(memory.string(path), pointer),
    fstat(descriptor, pointer) {
      const file = descriptors.get(descriptor);
      return file ? stat(file.path, pointer) : fail(ERRNO.EBADF);
    },
    read(descriptor, pointer, length) {
      const file = descriptors.get(descriptor);
      if (!file) return fail(ERRNO.EBADF);
      const chunk = file.content.subarray(file.position, file.position + length);
      memory.bytes.set(chunk, pointer);
      file.position += chunk.length;
      return chunk.length;
    },
    lseek(descriptor, offset, whence) {
      const file = descriptors.get(descriptor);
      if (!file) return fail(ERRNO.EBADF, -1n);
      const position = Number(offset) + [0, file.position, file.content.length][whence];
      if (!(position >= 0)) return fail(ERRNO.EINVAL, -1n);
      file.position = position;
      return BigInt(position);
    },
    mkdir: () => fail(ERRNO.EROFS),
    getcwd(pointer, size) {
      if (size < 2) return fail(ERRNO.EINVAL, 0);
      memory.bytes.set([0x2f, 0], pointer);
      return pointer;
    },

    // A mapping is a copy, as the memory of the extension is not the one of the page. Those of the
    // same content share one, so that the tables of a dictionary have it once.
    mmap(_address, length, _protection, _flags, descriptor, offset) {
      const file = descriptors.get(descriptor);
      if (!file) return fail(ERRNO.EBADF);
      const start = Number(offset);
      for (const [pointer, mapping] of mappings) {
        if (mapping.content === file.content && mapping.start === start && mapping.length === length) {
          mapping.count++;
          return pointer;
        }
      }
      const pointer = memory.exports.emscripten_builtin_memalign(PAGE_SIZE, length);
      if (pointer === 0) return fail(ERRNO.ENOMEM);
      memory.bytes.fill(0, pointer, pointer + length);
      memory.bytes.set(file.content.subarray(start, start + length), pointer);
      mappings.set(pointer, { content: file.content, start, length, count: 1 });
      return pointer;
    },
    munmap(pointer) {
      const mapping = mappings.get(pointer);
      if (!mapping) return fail(ERRNO.EINVAL);
      if (--mapping.count === 0) {
        mappings.delete(pointer);
        memory.exports.free(pointer);
      }
      return 0;
    },

    // The messages of the extension, which it writes to the standard error.
    write: (_descriptor, pointer, length) => write(pointer, length),
    writev(_descriptor, vectors, count) {
      let written = 0;
      for (let i = 0; i < count; i++) {
        const { view } = memory;
        written += write(view.getUint32(vectors + 8 * i, true), view.getUint32(vectors + 8 * i + 4, true));
      }
      return written;
    },
    strerror_r(code, pointer, size) {
      const name = Object.keys(ERRNO).find((key) => ERRNO[key] === code) ?? 'unknown error';
      const { written } = new TextEncoder().encodeInto(name, memory.bytes.subarray(pointer, pointer + size - 1));
      memory.bytes[pointer + written] = 0;
      return 0;
    },
    __errno_location: () => errno,

    // The allocator, on the one of SQLite WASM.
    calloc(count, size) {
      const pointer = memory.exports.malloc(count * size);
      if (pointer !== 0) memory.bytes.fill(0, pointer, pointer + count * size);
      return pointer;
    },
    posix_memalign(result, align, size) {
      const pointer = memory.exports.emscripten_builtin_memalign(align, size);
      if (pointer === 0) return ERRNO.ENOMEM;
      memory.view.setUint32(result, pointer, true);
      return 0;
    },

    // The process.
    getenv: (name) => variables.get(memory.string(name)) ?? 0,
    setenv: () => fail(ERRNO.EINVAL),
    sysconf: () => PAGE_SIZE, // All that is asked for.
    getentropy(pointer, length) {
      const random = crypto.getRandomValues(new Uint8Array(length));
      memory.bytes.set(random, pointer);
      return 0;
    },
    nanosleep: () => 0,
    abort() {
      throw new Error('lindera_sqlite has aborted');
    },
  };
}
