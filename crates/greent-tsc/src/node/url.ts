import { resolve } from "node:path";

export { URL, URLSearchParams };

class UrlError extends TypeError {
  code: string;
  constructor(message: string, code: string) { super(message); this.code = code; }
}

export function fileURLToPath(url: string | URL): string {
  const u = typeof url === "string" ? new URL(url) : url;
  if (u.protocol !== "file:") throw new UrlError("The URL must be of scheme file", "ERR_INVALID_URL_SCHEME");
  if (u.hostname !== "") throw new UrlError("File URL host must be \"localhost\" or empty on " + process.platform, "ERR_INVALID_FILE_URL_HOST");
  if (u.pathname.toLowerCase().includes("%2f")) throw new UrlError("File URL path must not include encoded / characters", "ERR_INVALID_FILE_URL_PATH");
  return decodeURIComponent(u.pathname);
}

export function pathToFileURL(path: string): URL {
  let to = resolve(path);
  if (path.endsWith("/") && !to.endsWith("/")) to += "/";
  const u = new URL("file:///");
  u.pathname = to.replaceAll("%", "%25").replaceAll("\\", "%5C").replaceAll("\n", "%0A").replaceAll("\r", "%0D").replaceAll("\t", "%09");
  return u;
}
