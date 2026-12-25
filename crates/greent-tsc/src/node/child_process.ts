// WebAssembly cannot start other programs: these only say so.
function none(name: string): never { throw new Error("child_process." + name + " is not supported: a WebAssembly program cannot start others"); }

export function spawn(...args: any[]): any { none("spawn"); }
export function spawnSync(...args: any[]): any { none("spawnSync"); }
export function exec(...args: any[]): any { none("exec"); }
export function execSync(...args: any[]): any { none("execSync"); }
export function execFile(...args: any[]): any { none("execFile"); }
export function execFileSync(...args: any[]): any { none("execFileSync"); }
export function fork(...args: any[]): any { none("fork"); }
