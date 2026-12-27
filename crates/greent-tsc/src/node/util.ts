import { same } from "greent:same";

export function inspect(x: unknown, options?: any): string {
  const to = new __Inspector();
  if (typeof options === "object" && options !== null) {
    for (const k of ["compact", "colors", "showHidden", "sorted", "getters", "maxArrayLength", "maxStringLength"]) {
      if (options[k] !== undefined && options[k] !== false && !(k === "compact" && options[k] === 3)) throw new Error("util.inspect: the option " + k + " is not supported yet");
    }
    if (options.compact === false) throw new Error("util.inspect: the option compact is not supported yet");
    if (options.depth === null) to.most = Infinity;
    else if (typeof options.depth === "number") to.most = options.depth;
    if (typeof options.breakLength === "number") to.width = options.breakLength;
  }
  return to.value(x, 0);
}
export function format(...args: unknown[]): string { return __format(...args); }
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
