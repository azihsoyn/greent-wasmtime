/* Turns __builtin_prefetch, which clang drops for wasm, into a call to the
 * import greent.prefetch, which is greent's own extension, not standard
 * WebAssembly. greent compiles a direct call to it as a prefetch instruction,
 * with Cranelift and with LLVM. On other runtimes the embedder has to define
 * the import, as a function that does nothing.
 * usage: clang ... -include guests/include/greent-prefetch.h */
#ifndef GREENT_PREFETCH_H
#define GREENT_PREFETCH_H
__attribute__((import_module("greent"), import_name("prefetch")))
void greent_prefetch(const volatile void *addr);
#define __builtin_prefetch(addr, ...) greent_prefetch((const volatile void *)(addr))
#endif
