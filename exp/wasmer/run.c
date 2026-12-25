// run PROGRAM.wasm CODE: runs code compiled by `wasmer compile` and prints the
// nanoseconds between bench.start and bench.end, or 0 and why there is none.
#include <stdio.h>
#include <stdlib.h>
#include <fcntl.h>
#include <string.h>
#include <time.h>
#include <sys/resource.h>
#include <unistd.h>
#include "wasm.h"
#include "wasmer.h"

static uint64_t t[2];
static uint64_t now(void) {
  struct timespec s;
  clock_gettime(CLOCK_MONOTONIC, &s);
  return s.tv_sec * 1000000000ull + s.tv_nsec;
}
// SG_USAGE: page faults and microseconds in the kernel so far, on stderr.
static void usage(void) {
  struct rusage u;
  if (!getenv("SG_USAGE") || getrusage(RUSAGE_SELF, &u)) return;
  fprintf(stderr, "USAGE %ld %lld\n", u.ru_minflt, u.ru_stime.tv_sec * 1000000ll + u.ru_stime.tv_usec);
}
// perf stat --control: count only between bench.start and bench.end.
static void perf(const char *cmd) {
  static int ctl = -1, ack;
  char b[8];
  if (!getenv("PERF_CTL")) return;
  if (ctl < 0) ctl = open(getenv("PERF_CTL"), O_WRONLY), ack = open(getenv("PERF_ACK"), O_RDONLY);
  if (write(ctl, cmd, strlen(cmd)) < 0 || read(ack, b, sizeof b) <= 0) _Exit(3);
}
static wasm_trap_t *start(const wasm_val_vec_t *a, wasm_val_vec_t *r) { usage(); perf("enable\n"); t[0] = now(); return NULL; }
static wasm_trap_t *end(const wasm_val_vec_t *a, wasm_val_vec_t *r) { t[1] = now(); perf("disable\n"); usage(); return NULL; }
static void fail(const char *what) {
  int n = wasmer_last_error_length();
  char *m = calloc(n + 1, 1);
  if (n > 0) wasmer_last_error_message(m, n);
  for (char *c = m; *c; c++) if (*c == '\n') *c = ' ';
  printf("0 %s: %s\n", what, m);
  exit(0);
}
static int is(const wasm_name_t *n, const char *s) {
  size_t k = n->size;
  if (k && !n->data[k - 1]) k--;
  return k == strlen(s) && !memcmp(n->data, s, k);
}
static int same(const wasm_name_t *a, const wasm_name_t *b) { return a->size == b->size && !memcmp(a->data, b->data, a->size); }

// TEXT_DUMP=FILE: the anonymous executable mappings, as "TEXT start size" on
// stderr, and their bytes one after another in FILE.
static void dump(void) {
  char l[512], p[8];
  unsigned long a, b, off, ino;
  FILE *m, *o;
  if (!getenv("TEXT_DUMP") || !(m = fopen("/proc/self/maps", "r")) || !(o = fopen(getenv("TEXT_DUMP"), "wb"))) return;
  while (fgets(l, sizeof l, m))
    if (sscanf(l, "%lx-%lx %7s %lx %*s %lu", &a, &b, p, &off, &ino) == 5 && p[0] == 'r' && p[2] == 'x' && !ino && !strchr(l, '[')) {
      fprintf(stderr, "TEXT %lu %lu\n", a, b - a);
      fwrite((void *)a, 1, b - a, o);
    }
  fclose(o);
}

int main(int argc, char **argv) {
  FILE *f = fopen(argv[2], "rb");
  if (!f) fail("no code");
  fseek(f, 0, SEEK_END);
  wasm_byte_vec_t code;
  wasm_byte_vec_new_uninitialized(&code, ftell(f));
  rewind(f);
  if (fread(code.data, 1, code.size, f) != code.size) fail("read");
  fclose(f);
  wasm_engine_t *engine = wasm_engine_new();
  wasm_store_t *store = wasm_store_new(engine);
  wasm_module_t *module = wasm_module_deserialize(store, &code);
  if (!module) fail("deserialize");
  char *dir = strdup(argv[1]);
  *strrchr(dir, '/') = 0;
  const char *alias = getenv("ALIAS");
  wasi_config_t *config = wasi_config_new("prog");
  wasi_config_capture_stdout(config);
  wasi_config_capture_stderr(config);
  if (!wasi_config_mapdir(config, alias ? alias : ".", dir)) fail("mapdir");
  wasi_env_t *env = wasi_env_new(store, config);
  if (!env) fail("wasi env");
  wasmer_named_extern_vec_t wasi;
  if (!wasi_get_unordered_imports(env, module, &wasi)) wasi.size = 0;
  wasm_importtype_vec_t types;
  wasm_module_imports(module, &types);
  wasm_extern_t **externs = calloc(types.size + 1, sizeof *externs);
  for (size_t i = 0; i < types.size; i++) {
    const wasm_name_t *m = wasm_importtype_module(types.data[i]), *n = wasm_importtype_name(types.data[i]);
    if (is(m, "bench")) {
      wasm_functype_t *ty = wasm_functype_new_0_0();
      externs[i] = wasm_func_as_extern(wasm_func_new(store, ty, is(n, "start") ? start : end));
    }
    for (size_t j = 0; j < wasi.size && !externs[i]; j++)
      if (same(m, wasmer_named_extern_module(wasi.data[j])) && same(n, wasmer_named_extern_name(wasi.data[j])))
        externs[i] = (wasm_extern_t *)wasmer_named_extern_unwrap(wasi.data[j]);
    if (!externs[i]) fail("unknown import");
  }
  wasm_extern_vec_t imports = {types.size, externs};
  wasm_trap_t *trap = NULL;
  wasm_instance_t *instance = wasm_instance_new(store, module, &imports, &trap);
  if (!instance) fail("instantiate");
  if (wasi.size && !wasi_env_initialize_instance(env, store, instance)) fail("wasi init");
  wasm_func_t *run = wasi_get_start_function(instance);
  if (!run) fail("no _start");
  wasm_val_vec_t none = WASM_EMPTY_VEC, out = WASM_EMPTY_VEC;
  trap = wasm_func_call(run, &none, &out);
  if (t[1] <= t[0]) {
    if (trap) {
      wasm_message_t m;
      wasm_trap_message(trap, &m);
      printf("0 trap: %.*s\n", (int)m.size, m.data);
    } else fail("no interval");
  } else printf("%llu\n", (unsigned long long)(t[1] - t[0]));
  fflush(stdout);
  dump();
  _Exit(0);
}
