export type Name = keyof typeof import("./lists.ts");
export const map = Object.fromEntries([["a", "b"]]) as Record<Name, string>;
