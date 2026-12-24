// `greent:threads`: functions that run on other cores.

// Runs `f` on a thread of its own, and gives what it returns. The objects
// that `f` uses are not copied: both threads see the same ones.
export function go<T>(f: () => T | Promise<T>): Promise<T> { return __go(f); }
