// `Blob` and `File`, which Node has as globals, for the files that name them.
function shown(v) {
  if (v === null || v === undefined) return String(v);
  if (typeof v === "string") return "type string ('" + v + "')";
  return typeof v === "object" ? "an instance of " + v.constructor.name : "type " + typeof v + " (" + String(v) + ")";
}
function refused(name, what, v) {
  const e = new TypeError("The \"" + name + "\" argument must be " + what + ". Received " + shown(v));
  e.code = "ERR_INVALID_ARG_TYPE";
  return e;
}
function typeOf(type) {
  type = `${type}`;
  return /[^\x20-\x7e]/.test(type) ? "" : type.toLowerCase();
}
function bytesOf(part, native) {
  if (part instanceof Blob) return part._bytes();
  if (part instanceof ArrayBuffer) return Buffer.from(new Uint8Array(part).slice());
  if (ArrayBuffer.isView(part)) return Buffer.from(new Uint8Array(part.buffer, part.byteOffset, part.byteLength).slice());
  const text = `${part}`;
  return Buffer.from(native ? text.replace(/\r\n?/g, "\n") : text);
}
class Blob {
  #bytes;
  #type;
  constructor(sources = [], options = {}) {
    if (sources === null || typeof sources !== "object" || typeof sources[Symbol.iterator] !== "function") throw refused("sources", "a sequence", sources);
    if (options !== null && options !== undefined && typeof options !== "object" && typeof options !== "function") throw refused("options", "of type object", options);
    const { type = "", endings = "transparent" } = options ?? {};
    if (`${endings}` !== "transparent" && `${endings}` !== "native") throw new TypeError("The property 'options.endings' is invalid. Received '" + endings + "'");
    const parts = [];
    for (const part of sources) parts.push(bytesOf(part, `${endings}` === "native"));
    this.#bytes = Buffer.concat(parts);
    this.#type = typeOf(type);
  }
  _bytes() { return this.#bytes; }
  get size() { return this.#bytes.length; }
  get type() { return this.#type; }
  slice(start = 0, end = this.size, type = "") {
    const out = new Blob([], { type });
    out.#bytes = Buffer.from(this.#bytes.subarray(start, end));
    return out;
  }
  async text() { return new TextDecoder().decode(this.#bytes); }
  async bytes() { return new Uint8Array(this.#bytes); }
  async arrayBuffer() { return new Uint8Array(this.#bytes).buffer; }
  async *stream() {
    for (let at = 0; at < this.size; at += 65536) yield new Uint8Array(this.#bytes.subarray(at, at + 65536));
  }
  [Symbol.for("nodejs.util.inspect.custom")]() { return "Blob { size: " + this.size + ", type: '" + this.type + "' }"; }
  get [Symbol.toStringTag]() { return "Blob"; }
}
class File extends Blob {
  #name;
  #modified;
  constructor(sources, name, options = {}) {
    if (arguments.length < 2) throw new TypeError("The \"fileBits\" and \"fileName\" arguments must be specified");
    super(sources, options);
    this.#name = `${name}`;
    this.#modified = options?.lastModified === undefined ? Date.now() : Number(options.lastModified);
  }
  get name() { return this.#name; }
  get lastModified() { return this.#modified; }
  [Symbol.for("nodejs.util.inspect.custom")]() { return "File { size: " + this.size + ", type: '" + this.type + "', name: '" + this.name + "', lastModified: " + this.lastModified + " }"; }
  get [Symbol.toStringTag]() { return "File"; }
}
export { Blob, File };
