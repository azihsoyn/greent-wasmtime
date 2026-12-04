/* Turns __builtin_prefetch, which clang drops for wasm, into a call to the
 * import greent.prefetch. greent compiles a direct call to it as a prefetch
 * instruction (LLVM) or as nothing (Cranelift). Other runtimes can satisfy the
 * import with a function that does nothing.
 * usage: clang ... -include guests/include/greent-prefetch.h */
#ifndef GREENT_PREFETCH_H
#define GREENT_PREFETCH_H
__attribute__((import_module("greent"), import_name("prefetch")))
void greent_prefetch(const volatile void *addr);
#define __builtin_prefetch(addr, ...) greent_prefetch((const volatile void *)(addr))
#endif
