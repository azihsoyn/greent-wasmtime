import { same } from "greent:same";

export { TextEncoder, TextDecoder };
export function inspect(x: unknown, options?: any): string {
  const to = new __Inspector();
  if (typeof options === "object" && options !== null) {
    to.sorted = options.sorted === true;
    if (options.maxArrayLength === null) to.items = Infinity; else if (typeof options.maxArrayLength === "number") to.items = options.maxArrayLength;
    if (options.maxStringLength === null) to.chars = Infinity; else if (typeof options.maxStringLength === "number") to.chars = options.maxStringLength;
    to.tight = options.compact === true && options.breakLength === Infinity;
    for (const k of ["compact", "colors", "showHidden", "sorted", "getters"]) {
      if (options[k] !== undefined && options[k] !== false && !(k === "compact" && (options[k] === 3 || (options[k] === true && options.breakLength === Infinity))) && !(k === "sorted" && options[k] === true)) throw new Error("util.inspect: the option " + k + " is not supported yet");
    }
    if (options.compact === false) throw new Error("util.inspect: the option compact is not supported yet");
    if (options.depth === null) to.most = Infinity;
    else if (typeof options.depth === "number") to.most = options.depth;
    if (typeof options.breakLength === "number") to.width = options.breakLength;
  }
  return to.value(x, 0);
}
export function format(...args: unknown[]): string { return __format(...args); }
export function formatWithOptions(options: any, ...args: unknown[]): string {
  if (args.length > 1 && typeof args[0] === "string" && args[0].includes("%")) {
    // It throws for the options that are not supported.
    inspect(undefined, options);
    return __format(...args);
  }
  return args.map((x) => (typeof x === "string" ? x : inspect(x, options))).join(" ");
}
export function isDeepStrictEqual(a: unknown, b: unknown): boolean { return same(a, b, true); }

// A function whose last argument is called with an error or a value.
export function promisify(f: (...args: any[]) => any): (...args: any[]) => Promise<any> {
  return (...args: any[]): Promise<any> => new Promise<any>((resolve, reject) => {
    f(...args, (e: any, x: any): void => { if (e) reject(e); else resolve(x); });
  });
}

// The compiler takes out the calls that it knows, with the names of classes.
export function inherits(ctor: any, superCtor: any): void {
  throw new Error("util.inherits is only supported as a statement with the names of two classes");
}

export function deprecate(f: any, message: string, code?: string): any {
  let warned = false;
  return (...args: any[]): any => {
    if (!warned) {
      warned = true;
      console.error("DeprecationWarning: " + message);
    }
    return f(...args);
  };
}

export function stripVTControlCharacters(s: string): string {
  return s.replace(/[\u001B\u009B][[\]()#;?]*(?:(?:(?:(?:;[-a-zA-Z\d\/\#&.:=?%@~_]+)*|[a-zA-Z\d]+(?:;[-a-zA-Z\d\/\#&.:=?%@~_]*)*)?(?:\u0007|\u001B\u005C|\u009C))|(?:(?:\d{1,4}(?:;\d{0,4})*)?[\dA-PR-TZcf-nq-uy=><~]))/g, "");
}

type Option = { type: any; short?: any; multiple?: any; default?: any };
type Config = { args?: string[]; options?: unknown; strict?: boolean; allowPositionals?: boolean; allowNegative?: boolean; tokens?: boolean };
type Value = string | boolean | (string | boolean)[] | undefined;
class ParseError extends TypeError {
  code: string;
  constructor(message: string, code: string) { super(message); this.code = code; }
}

export function parseArgs(config: Config = {}): { values: Record<string, any>; positionals: string[]; tokens?: any[] } {
  const options = (config.options ?? {}) as Record<string, Option>, strict = config.strict ?? true, free = config.allowPositionals ?? !strict;
  const args = config.args ?? process.argv.slice(2);
  const values: Record<string, any> = Object.create(null), positionals: string[] = [];
  const shorts = new Map<string, string>();
  for (const [name, o] of Object.entries(options)) if (o.short !== undefined) shorts.set(o.short, name);
  // `at` is where the option being read is.
  const tokens: any[] = [];
  let at = 0;
  const store = (name: string, shown: string, v: string | undefined, inline?: boolean): void => {
    if (config.tokens === true) {
      const to = v === undefined && config.allowNegative === true && name.startsWith("no-") && options[name.slice(3)]?.type === "boolean" && options[name] === undefined ? name.slice(3) : name;
      tokens.push({ kind: "option", name: to, rawName: shown, index: at, value: v, inlineValue: inline });
    }
    let known = options[name], to = name, value: string | boolean = v ?? true;
    if (known === undefined && config.allowNegative === true && v === undefined && name.startsWith("no-")) {
      const other = options[name.slice(3)];
      if (other !== undefined && other.type === "boolean") { known = other; to = name.slice(3); value = false; }
    }
    if (strict) {
      if (known === undefined) {
        const hint = free ? ". To specify a positional argument starting with a '-', place it at the end of the command after '--', as in '-- " + JSON.stringify(shown) : "";
        throw new ParseError("Unknown option '" + shown + "'" + hint, "ERR_PARSE_ARGS_UNKNOWN_OPTION");
      }
      const both = (known.short !== undefined ? "-" + known.short + ", " : "") + "--" + to;
      if (known.type === "string" && v === undefined) throw new ParseError("Option '" + both + " <value>' argument missing", "ERR_PARSE_ARGS_INVALID_OPTION_VALUE");
      if (known.type === "boolean" && v !== undefined) throw new ParseError("Option '" + both + "' does not take an argument", "ERR_PARSE_ARGS_INVALID_OPTION_VALUE");
    }
    if (known !== undefined && known.multiple === true) {
      const old = values[to];
      if (Array.isArray(old)) old.push(value);
      else values[to] = [value];
    } else values[to] = value;
  };
  const text = (name: string): boolean => options[name]?.type === "string";
  for (let i = 0; i < args.length; i++) {
    const a = args[i];
    at = i;
    if (a === "--") {
      tokens.push({ kind: "option-terminator", index: i });
      for (let k = i + 1; k < args.length; k++) { positionals.push(args[k]); tokens.push({ kind: "positional", index: k, value: args[k] }); }
      break;
    }
    if (a.startsWith("--")) {
      const end = a.indexOf("=");
      if (end > 2) store(a.slice(2, end), a.slice(0, end), a.slice(end + 1), true);
      else if (text(a.slice(2)) && i + 1 < args.length) store(a.slice(2), a, strict ? following(args[++i], a, a.slice(2)) : args[++i], false);
      else store(a.slice(2), a, undefined);
    } else if (a.length > 1 && a.startsWith("-")) {
      for (let k = 1; k < a.length; k++) {
        const name = shorts.get(a[k]) ?? a[k];
        if (!text(name)) { store(name, "-" + a[k], undefined); continue; }
        if (k + 1 < a.length) store(name, "-" + a[k], a.slice(k + 1), true);
        else if (i + 1 >= args.length) store(name, "-" + a[k], undefined);
        else store(name, "-" + a[k], strict ? following(args[++i], "-" + a[k], name) : args[++i], false);
        break;
      }
    } else {
      if (!free) throw new ParseError("Unexpected argument '" + a + "'. This command does not take positional arguments", "ERR_PARSE_ARGS_UNEXPECTED_POSITIONAL");
      positionals.push(a);
      tokens.push({ kind: "positional", index: i, value: a });
    }
  }
  if (strict && !free && positionals.length > 0) throw new ParseError("Unexpected argument '" + positionals[0] + "'. This command does not take positional arguments", "ERR_PARSE_ARGS_UNEXPECTED_POSITIONAL");
  for (const [name, o] of Object.entries(options)) if (o.default !== undefined && values[name] === undefined) values[name] = o.default as Value;
  return config.tokens === true ? { values, positionals, tokens } : { values, positionals };
}
function following(value: string, shown: string, name: string): string {
  if (value.length > 1 && value.startsWith("-")) {
    const use = shown.startsWith("--") ? "'" + shown + "=-XYZ'" : "'--" + name + "=-XYZ' or '" + shown + "-XYZ'";
    throw new ParseError("Option '" + shown + "' argument is ambiguous.\nDid you forget to specify the option argument for '" + shown + "'?\nTo specify an option argument starting with a dash use " + use + ".", "ERR_PARSE_ARGS_INVALID_OPTION_VALUE");
  }
  return value;
}

const STYLES: Record<string, [number, number]> = {
  reset: [0, 0], bold: [1, 22], dim: [2, 22], italic: [3, 23], underline: [4, 24], blink: [5, 25], inverse: [7, 27], hidden: [8, 28], strikethrough: [9, 29], doubleunderline: [21, 24], framed: [51, 54], overlined: [53, 55],
  black: [30, 39], red: [31, 39], green: [32, 39], yellow: [33, 39], blue: [34, 39], magenta: [35, 39], cyan: [36, 39], white: [37, 39], gray: [90, 39], grey: [90, 39],
  redBright: [91, 39], greenBright: [92, 39], yellowBright: [93, 39], blueBright: [94, 39], magentaBright: [95, 39], cyanBright: [96, 39], whiteBright: [97, 39],
  bgBlack: [40, 49], bgRed: [41, 49], bgGreen: [42, 49], bgYellow: [43, 49], bgBlue: [44, 49], bgMagenta: [45, 49], bgCyan: [46, 49], bgWhite: [47, 49], bgGray: [100, 49], bgGrey: [100, 49],
  bgRedBright: [101, 49], bgGreenBright: [102, 49], bgYellowBright: [103, 49], bgBlueBright: [104, 49], bgMagentaBright: [105, 49], bgCyanBright: [106, 49], bgWhiteBright: [107, 49],
};
// As in Node, there are no colors where the output is no terminal, unless
// `validateStream` is `false`.
export function styleText(format: string | string[], text: string, options?: { validateStream?: boolean; stream?: { isTTY?: boolean } }): string {
  let start = "", end = "";
  for (const f of typeof format === "string" ? [format] : format) {
    const codes = STYLES[f];
    if (codes === undefined) throw new TypeError("The argument 'format' must be one of: " + Object.keys(STYLES).map((k) => "'" + k + "'").join(", ") + ". Received '" + f + "'");
    start += "\x1b[" + codes[0] + "m";
    end = "\x1b[" + codes[1] + "m" + end;
  }
  if ((options?.validateStream ?? true) && (options?.stream ?? process.stdout).isTTY !== true) return text;
  return start + text + end;
}

export const types = {
  isDate: (x: unknown): x is Date => x instanceof Date,
  isRegExp: (x: unknown): x is RegExp => x instanceof RegExp,
  isMap: (x: unknown): boolean => __typeName(x) === "Map",
  isSet: (x: unknown): boolean => __typeName(x) === "Set",
  isWeakMap: (x: unknown): boolean => __typeName(x) === "WeakMap",
  isWeakSet: (x: unknown): boolean => __typeName(x) === "WeakSet",
  isPromise: (x: unknown): boolean => __typeName(x) === "Promise",
  isNativeError: (x: unknown): x is Error => x instanceof Error,
  isArrayBuffer: (x: unknown): boolean => __typeName(x) === "ArrayBuffer",
  isSharedArrayBuffer: (x: unknown): boolean => __typeName(x) === "SharedArrayBuffer",
  isAnyArrayBuffer: (x: unknown): boolean => __typeName(x) === "ArrayBuffer" || __typeName(x) === "SharedArrayBuffer",
  isTypedArray: (x: unknown): boolean => TYPED.includes(__typeName(x)),
  isArrayBufferView: (x: unknown): boolean => __typeName(x) === "DataView" || TYPED.includes(__typeName(x)),
  isUint8Array: (x: unknown): boolean => __typeName(x) === "Uint8Array" || __typeName(x) === "Buffer",
  isAsyncFunction: (x: unknown): boolean => typeof x === "function" && __functionKind(x).startsWith("Async"),
  isGeneratorFunction: (x: unknown): boolean => typeof x === "function" && __functionKind(x).includes("Generator"),
  isGeneratorObject: (x: unknown): boolean => __typeName(x) === "Generator" || __typeName(x) === "AsyncGenerator",
};
const TYPED: string[] = ["Buffer", "Uint8Array", "Uint8ClampedArray", "Uint16Array", "Uint32Array", "Int8Array", "Int16Array", "Int32Array", "Float32Array", "Float64Array", "BigInt64Array", "BigUint64Array"];
// There are no positions in the source while a program runs: this list is as
// empty as the `stack` of errors.
export function getCallSites(count?: number): any[] { return []; }
interface DebugLog { (...args: any[]): void; enabled: boolean }
// `NODE_DEBUG=name,other` turns the messages of those names on.
export function debuglog(section: string, done?: (f: any) => void): any {
  const name = section.toUpperCase();
  const asked = (process.env.NODE_DEBUG ?? "").toUpperCase().split(",").map((s) => s.trim());
  const enabled = asked.some((s) => s === name || s === "*" || s.endsWith("*") && name.startsWith(s.slice(0, -1)));
  const log: DebugLog = Object.assign((...args: any[]): void => { if (enabled) console.error(name + " " + process.pid + ": " + format(...args)); }, { enabled });
  if (done !== undefined) done(log);
  return log;
}
export const debug: any = debuglog;
