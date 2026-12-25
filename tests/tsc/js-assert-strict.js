// `strict` of `node:assert`, and the module `assert/strict`.
{ const assert = require("assert").strict; try { assert.equal(1, "1"); } catch (e) { console.log(e.code); } assert(true); assert.deepEqual([1], [1]); }
{ const assert = require("assert/strict"); try { assert.deepEqual([1], ["1"]); } catch (e) { console.log(e.code); } assert.notEqual(1, 2); }
{ const assert = require("assert"); assert.strict.equal(1, 1); try { assert.strict.equal(1, "1"); } catch (e) { console.log(e.code); } assert.equal(1, "1"); }
{ const { strict } = require("node:assert"); try { strict.notEqual(1, 1); } catch (e) { console.log(e.code); } strict(1); strict.ok(1); }
