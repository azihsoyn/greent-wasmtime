importScripts("./classic.js", "classic2.ts");
postMessage(`${self.name} ${(globalThis as any).classicValue} ${(globalThis as any).classic2}`);
