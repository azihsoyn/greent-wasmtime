"use strict";
const { twice, K, count, base } = require("./lib");
const two = require("./two.js");
const add = require("./one");
const os = require("node:path");
console.log(twice(4), new K().hi(), count(), base("/a/b.txt"), two.f(2), two.g(2), two.a, add(1, 2), os.join("a", "b"));
if (require.main === module) console.log("main");
