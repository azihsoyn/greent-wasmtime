import { resourceLimits } from "node:worker_threads";
import process from "node:process";
console.log("hello from", "worker", resourceLimits.maxOldGenerationSizeMb);
process.exit(3);
