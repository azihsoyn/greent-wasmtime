export class StringDecoder {
  encoding: string;
  // The start of a character whose other bytes have not come yet.
  #begun: Buffer = Buffer.alloc(0);
  constructor(encoding: BufferEncoding = "utf8") {
    const name = encoding.toLowerCase();
    this.encoding = name === "utf-8" ? "utf8" : name === "ucs2" || name === "ucs-2" || name === "utf-16le" ? "utf16le" : name === "binary" ? "latin1" : name;
  }
  // How many of the bytes make whole characters.
  #whole(b: Buffer): number {
    const n = b.length;
    if (this.encoding === "utf8") {
      let at = n - 1;
      while (at >= 0 && n - at < 4 && (b[at] & 0xc0) === 0x80) at--;
      return at >= 0 && b[at] >= 0xc0 && n - at < (b[at] >= 0xf0 ? 4 : b[at] >= 0xe0 ? 3 : 2) ? at : n;
    }
    if (this.encoding === "utf16le") {
      const even = n - (n % 2);
      return even >= 2 && (b[even - 1] & 0xfc) === 0xd8 ? even - 2 : even;
    }
    return this.encoding === "base64" || this.encoding === "base64url" ? n - (n % 3) : n;
  }
  write(chunk: string | Uint8Array): string {
    if (typeof chunk === "string") return chunk;
    const part = Buffer.from(chunk), all = this.#begun.length === 0 ? part : Buffer.concat([this.#begun, part]);
    const end = this.#whole(all);
    this.#begun = all.subarray(end);
    return all.toString(this.encoding as BufferEncoding, 0, end);
  }
  end(chunk?: string | Uint8Array): string {
    const first = chunk === undefined ? "" : this.write(chunk), rest = this.#begun;
    this.#begun = Buffer.alloc(0);
    return first + rest.toString(this.encoding as BufferEncoding);
  }
}
