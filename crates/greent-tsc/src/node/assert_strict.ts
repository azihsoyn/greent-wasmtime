// `node:assert/strict`, which `node:assert` also has as `strict`.
export {
  AssertionError, deepStrictEqual, doesNotThrow, fail, match, notDeepStrictEqual, notStrictEqual, ok, ok as default, rejects, strictEqual, throws,
  strictEqual as equal, notStrictEqual as notEqual, deepStrictEqual as deepEqual, notDeepStrictEqual as notDeepEqual,
} from "node:assert";
