function f() { const l = Error.stackTraceLimit; Error.stackTraceLimit = 0; const e = new Error("x"); Error.stackTraceLimit = l; return e; } console.log(f().message, Error.stackTraceLimit);
