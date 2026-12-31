import { fileType } from "greent:sys";

// A terminal is a character device.
export function isatty(fd: number): boolean { return fd >= 0 && fd <= 2 && fileType(fd) === 2; }

type Env = Record<string, string | undefined>;
const CI: [string, number][] = [["APPVEYOR", 8], ["BUILDKITE", 8], ["CIRCLECI", 24], ["DRONE", 8], ["GITEA_ACTIONS", 24], ["GITHUB_ACTIONS", 24], ["GITLAB_CI", 8], ["TRAVIS", 8]];
const TERMS = " eterm cons25 console cygwin dtterm gnome hurd jfbterm konsole kterm mlterm putty st ";
// The bits of a color, from what the environment says about the terminal.
function depth(env: Env): number {
  const force = env["FORCE_COLOR"];
  if (force !== undefined) return force === "" || force === "1" || force === "true" ? 4 : force === "2" ? 8 : force === "3" ? 24 : 1;
  const term = env["TERM"] ?? "";
  if ((env["NODE_DISABLE_COLORS"] ?? "") !== "" || (env["NO_COLOR"] ?? "") !== "" || term === "dumb") return 1;
  if ((env["TMUX"] ?? "") !== "") return 24;
  if (env["TF_BUILD"] !== undefined && env["AGENT_NAME"] !== undefined) return 4;
  if (env["CI"] !== undefined) {
    for (const [name, bits] of CI) if (env[name] !== undefined) return bits;
    return env["CI_NAME"] === "codeship" ? 8 : 1;
  }
  const city = env["TEAMCITY_VERSION"];
  if (city !== undefined) return /^(9\.(0*[1-9]\d*)\.|\d{2,}\.)/.test(city) ? 4 : 1;
  const program = env["TERM_PROGRAM"] ?? "";
  if (program === "iTerm.app") return /^([0-2]\.|$)/.test(env["TERM_PROGRAM_VERSION"] ?? "") ? 8 : 24;
  if (program === "HyperTerm" || program === "MacTerm") return 24;
  if (program === "Apple_Terminal") return 8;
  const color = env["COLORTERM"] ?? "";
  if (color === "truecolor" || color === "24bit" || term.includes("truecolor")) return 24;
  if (term.startsWith("xterm-256")) return 8;
  const name = term.toLowerCase();
  if (name === "mosh" || name === "rxvt-unicode-24bit" || name === "terminator" || name === "xterm-kitty") return 24;
  if (name !== "" && (TERMS.includes(" " + name + " ") || /ansi|color|linux|direct|^con[0-9]*x[0-9]|^rxvt|^screen|^xterm|^vt100|^vt220/.test(name))) return 4;
  return color !== "" ? 4 : 1;
}

function hasColors(count?: number | Env, env?: Env): boolean {
  if (typeof count === "number") return count <= 2 ** depth(env ?? process.env);
  return 16 <= 2 ** depth(count ?? env ?? process.env);
}
// Not a class yet: programs ask its prototype for the colors.
export const WriteStream = { prototype: { getColorDepth(env?: Env): number { return depth(env ?? process.env); }, hasColors } };
