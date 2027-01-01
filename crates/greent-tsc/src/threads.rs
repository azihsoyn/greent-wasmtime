//! Programs with threads (`go` of `greent:threads`). Each `go` starts a
//! thread of WASI. Every GC type is shared and all threads have one heap, so
//! what a function captured goes to the other thread as it is.
//!
//! The program's variables are shared too. A thread has its own state of the
//! library (jobs, timers), which `$thread_main` makes, and its own block of
//! memory for output and scratch.

use swc_common::Span;
use swc_ecma_ast as ast;

use super::{Compiler, Func, Kind, Ty, R};

/// The library's variables that all threads share start with this.
const SHARED: &str = "__sharedState";

/// Words of a block: see `RUNTIME`.
const RUNTIME: &str = "
;; The block of this thread: 0 to 8191 of the memory for the main thread.
;; 200 the lock of its inbox, 204 whether something was posted to it,
;; 212 the next free block, 236 the lock of the promises that it made, 228 whether `Atomics.notify` woke it, 224 (of the main thread's) the lock for memory
;; from 65536 on, 256 to 511 what threads that wait for a `Mutex` wait on. Of the main thread's block also: 208 the first
;; free block, 216 how many were made, 220 a lock for these and for
;; `__sharedState`.
;;
;; To find out that no thread can go on, 776 of the main thread's block counts
;; the other threads, and 772 those of all that wait without an end. The one
;; that wakes another also takes it out of 772, so if all are in there, nothing
;; is left that could wake one. 768 is the lock of these two, 512 to 767 counts
;; who waits at each word from 256 on, and 232 of each block is the word that
;; its thread waits on, or 0.
(global $rt_stuck (mut i32) (i32.const 0))
;; Counts this thread as one more that waits; 0 if all do. With the lock.
(func $rt_idle (result i32)
  (i32.store (i32.const 772) (i32.add (i32.load (i32.const 772)) (i32.const 1)))
  (global.set $rt_stuck (i32.and (i32.const DETECT) (i32.gt_s (i32.load (i32.const 772)) (i32.load (i32.const 776)))))
  (i32.eqz (global.get $rt_stuck)))
;; Takes the thread with the block `$b` out again, if it still waits on `$p`.
(func $rt_busy (param $b i32) (param $p i32)
  (if (i32.ne (i32.atomic.load offset=232 (local.get $b)) (local.get $p)) (then (return)))
  (call $rt_lock (i32.const 768))
  (if (i32.eq (i32.atomic.load offset=232 (local.get $b)) (local.get $p))
    (then
      (i32.atomic.store offset=232 (local.get $b) (i32.const 0))
      (i32.store (i32.const 772) (i32.sub (i32.load (i32.const 772)) (i32.const 1)))))
  (call $rt_unlock (i32.const 768)))
;; Until word `$p` of this thread's block is not 0, or `$ms` milliseconds.
(func $rt_wait_on (param $p i32) (param $ms f64) (local $go i32)
  (if (f64.lt (local.get $ms) (f64.const inf))
    (then
      (drop (memory.atomic.wait32 (local.get $p) (i32.const 0) (i64.trunc_sat_f64_s (f64.ceil (f64.mul (local.get $ms) (f64.const 1000000))))))
      (return)))
  (call $rt_lock (i32.const 768))
  ;; Before the word is read: who sets it looks here after that.
  (i32.atomic.store offset=232 (global.get $rt_mem) (local.get $p))
  (if (i32.atomic.load (local.get $p))
    (then (i32.atomic.store offset=232 (global.get $rt_mem) (i32.const 0)))
    (else (local.set $go (call $rt_idle))))
  (call $rt_unlock (i32.const 768))
  (if (local.get $go)
    (then
      (drop (memory.atomic.wait32 (local.get $p) (i32.const 0) (i64.const -1)))
      (call $rt_busy (global.get $rt_mem) (local.get $p)))))
;; Until the word `$p` from 256 on is not `$v`.
(func $rt_park (param $p i32) (param $v i32) (local $go i32)
  (call $rt_lock (i32.const 768))
  (if (i32.eq (i32.atomic.load (local.get $p)) (local.get $v))
    (then
      (i32.store offset=256 (local.get $p) (i32.add (i32.load offset=256 (local.get $p)) (i32.const 1)))
      (local.set $go (call $rt_idle))))
  (call $rt_unlock (i32.const 768))
  ;; The notify of the `$rt_unpark` before can come late and end this wait. The
  ;; word only changes when one takes this thread out of the count.
  (if (local.get $go)
    (then (loop $again
      (drop (memory.atomic.wait32 (local.get $p) (local.get $v) (i64.const -1)))
      (br_if $again (i32.eq (i32.atomic.load (local.get $p)) (local.get $v)))))))
(func $rt_start (result i32) (local $id i32)
  (drop (i32.atomic.rmw.add (i32.const 776) (i32.const 1)))
  (local.set $id (call $rt_spawn (i32.const 0)))
  (if (i32.lt_s (local.get $id) (i32.const 0)) (then (drop (i32.atomic.rmw.sub (i32.const 776) (i32.const 1)))))
  (local.get $id))
;; Whether all others wait when this thread ends.
(func $rt_last (result i32)
  (call $rt_lock (i32.const 768))
  (drop (i32.atomic.rmw.sub (i32.const 776) (i32.const 1)))
  (global.set $rt_stuck (i32.and (i32.const DETECT) (i32.gt_s (i32.load (i32.const 772)) (i32.load (i32.const 776)))))
  (call $rt_unlock (i32.const 768))
  (global.get $rt_stuck))
(global $rt_mem (mut i32) (i32.const 0))
(func $rt_lock (param $p i32)
  (if (i32.eqz (i32.atomic.rmw.cmpxchg (local.get $p) (i32.const 0) (i32.const 1))) (then (return)))
  (block $done (loop $l
    (br_if $done (i32.eqz (i32.atomic.rmw.xchg (local.get $p) (i32.const 2))))
    (drop (memory.atomic.wait32 (local.get $p) (i32.const 2) (i64.const -1)))
    (br $l))))
(func $rt_unlock (param $p i32)
  (if (i32.eq (i32.atomic.rmw.xchg (local.get $p) (i32.const 0)) (i32.const 2))
    (then (drop (memory.atomic.notify (local.get $p) (i32.const 1))))))
(func $rt_unpark (param $p i32)
  (call $rt_lock (i32.const 768))
  (drop (i32.atomic.rmw.add (local.get $p) (i32.const 1)))
  (i32.store (i32.const 772) (i32.sub (i32.load (i32.const 772)) (i32.load offset=256 (local.get $p))))
  (i32.store offset=256 (local.get $p) (i32.const 0))
  (call $rt_unlock (i32.const 768))
  (drop (memory.atomic.notify (local.get $p) (i32.const -1))))
(global $rt_depth (mut i32) (i32.const 0))
(func $rt_alone
  (if (i32.eqz (global.get $rt_depth)) (then (call $rt_lock (i32.const 224))))
  (global.set $rt_depth (i32.add (global.get $rt_depth) (i32.const 1))))
(func $rt_shared
  (global.set $rt_depth (i32.sub (global.get $rt_depth) (i32.const 1)))
  (if (i32.eqz (global.get $rt_depth)) (then (call $rt_unlock (i32.const 224)))))
(func $rt_wake (param $p i32)
  (i32.atomic.store (local.get $p) (i32.const 1))
  (call $rt_busy (i32.and (local.get $p) (i32.const -8192)) (local.get $p))
  (drop (memory.atomic.notify (local.get $p) (i32.const 1))))
;; Until something is posted to this thread, or `$ms` milliseconds.
(func $rt_wait (param $ms f64)
  (call $rt_flush)
  (call $rt_wait_on (i32.add (global.get $rt_mem) (i32.const 204)) (local.get $ms)))
(func $rt_enter (local $b i32) (local $pages i32)
  (call $rt_lock (i32.const 220))
  (local.set $b (i32.load (i32.const 208)))
  (if (local.get $b)
    (then (i32.store (i32.const 208) (i32.load offset=212 (local.get $b))))
    (else
      ;; Far from where the modules of Node read and write.
      (local.set $b (i32.add (i32.const 0x10000000) (i32.mul (i32.load (i32.const 216)) (i32.const 8192))))
      (i32.store (i32.const 216) (i32.add (i32.load (i32.const 216)) (i32.const 1)))
      (local.set $pages (i32.sub (i32.shr_u (i32.add (local.get $b) (i32.const 73727)) (i32.const 16)) (memory.size)))
      (if (i32.gt_s (local.get $pages) (i32.const 0)) (then
        (if (i32.lt_s (memory.grow (local.get $pages)) (i32.const 0)) (then unreachable))))))
  (call $rt_unlock (i32.const 220))
  (i32.atomic.store offset=204 (local.get $b) (i32.const 0))
  (i32.atomic.store offset=232 (local.get $b) (i32.const 0))
  (global.set $rt_mem (local.get $b))
  (global.set $rt_pos (i32.add (local.get $b) (i32.const 1024))))
(func $rt_leave
  (call $rt_flush)
  (call $rt_lock (i32.const 220))
  (i32.store offset=212 (global.get $rt_mem) (i32.load (i32.const 208)))
  (i32.store (i32.const 208) (global.get $rt_mem))
  (call $rt_unlock (i32.const 220)))
";

/// A place in the block of the thread, in `runtime.wat` and `promises.rs`.
const PLACE: &str = "(i32.const (;@;) ";

impl<'a> Compiler<'a> {
    /// Whether the program starts threads.
    pub(super) fn starts_threads(&self) -> bool {
        ["__go", "__startWorker"].iter().any(|f| self.spec.library.contains(*f))
    }

    /// Whether it uses what threads need: also a program that only waits.
    pub(super) fn threaded(&self) -> bool {
        ["__go", "__startWorker", "__here", "__sleepOn", "__sleepAsync", "__wakeUp"].iter().any(|f| self.spec.library.contains(*f))
    }

    /// `__lock(p)` and the like.
    pub(super) fn thread_call(&mut self, func: &mut Func, c: &ast::CallExpr, name: &str) -> R<Option<Ty>> {
        // An `Int32Array` has functions of its own.
        if name.starts_with("__Atomics_") && !c.args.is_empty() && c.args.iter().all(|a| a.spread.is_none()) {
            let word = format!("{name}_word");
            let words = self.class_ids.get(super::typed::WORDS).copied();
            let big = format!("{name}_big");
            if self.decls.contains_key(&big) {
                let ty = self.type_aside(func, &c.args[0].expr)?;
                if self.is_big_typed(ty) {
                    let callee = ast::Expr::Ident(ast::Ident::new_no_ctxt(big.into(), c.span));
                    return self.call(func, &ast::CallExpr { callee: ast::Callee::Expr(Box::new(callee)), ..c.clone() }).map(Some);
                }
            }
            if self.decls.contains_key(&word) && words.is_some() && self.type_aside(func, &c.args[0].expr).ok() == words.map(Ty::Obj) {
                let callee = ast::Expr::Ident(ast::Ident::new_no_ctxt(word.into(), c.span));
                return self.call(func, &ast::CallExpr { callee: ast::Callee::Expr(Box::new(callee)), ..c.clone() }).map(Some);
            }
        }
        let (code, ret) = match name {
            // One thread needs none.
            "__lock" | "__unlock" if !self.threaded() => return Ok(Some(Ty::Void)),
            "__lock" => ("call $rt_lock", Ty::Void),
            "__unlock" => ("call $rt_unlock", Ty::Void),
            "__wake" => ("call $rt_wake", Ty::Void),
            // Whether something was posted since it was last asked.
            "__posted" => ("i32.const 0\ni32.atomic.rmw.xchg", Ty::Bool),
            "__block" => ("global.get $rt_mem", Ty::Int),
            "__start" => ("call $rt_start", Ty::Int),
            // Whether no thread can go on, found when this one was to wait
            // or ended.
            "__stuck" => ("global.get $rt_stuck", Ty::Bool),
            "__last" => ("call $rt_last", Ty::Bool),
            // `state[0]` of a lock: 0 free, 1 held, 2 held and waited for.
            "__cas0" => {
                let of = self.expr(func, &c.args[0].expr)?;
                debug_assert_eq!(of, Ty::Arr(2));
                self.impure(func);
                func.emit("i32.const 0\ni32.const 0\ni32.const 1\narray.atomic.rmw.cmpxchg seqcst $A2");
                return Ok(Some(Ty::Int));
            }
            "__swap0" => {
                self.expr(func, &c.args[0].expr)?;
                self.impure(func);
                func.emit("i32.const 0");
                self.operand32(func, &c.args[1].expr)?;
                func.emit("array.atomic.rmw.xchg seqcst $A2");
                return Ok(Some(Ty::Int));
            }
            // `__atomic("add", a, i, x)`: what `a[i]` was.
            "__atomic" => {
                let ast::Expr::Lit(ast::Lit::Str(op)) = &*c.args[0].expr else { unreachable!("as the library calls it") };
                let op = op.value.to_string_lossy();
                self.expr(func, &c.args[1].expr)?;
                self.impure(func);
                for a in &c.args[2..] {
                    self.operand32(func, &a.expr)?;
                }
                let (code, ret) = match &*op {
                    "get" => ("array.atomic.get seqcst $A2".into(), Ty::Int),
                    "set" => ("array.atomic.set seqcst $A2".into(), Ty::Void),
                    op => (format!("array.atomic.rmw.{op} seqcst $A2"), Ty::Int),
                };
                func.emit(&code);
                return Ok(Some(ret));
            }
            // Runs the statements of the file for a `Worker`.
            "__runWorker" => {
                self.impure(func);
                let k = func.temp(Ty::Int);
                self.operand32(func, &c.args[0].expr)?;
                func.emit(&format!("local.set {k}"));
                for i in 0..self.workers {
                    func.emit(&format!("local.get {k}\ni32.const {i}\ni32.eq\nif\ncall $worker_{i}\nend"));
                }
                return Ok(Some(Ty::Void));
            }
            "__waitFor" => {
                self.impure(func);
                self.operand32(func, &c.args[0].expr)?;
                let ty = self.expr(func, &c.args[1].expr)?;
                self.coerce(func, c.span, Ty::Num, ty)?;
                func.emit("call $rt_wait_on");
                return Ok(Some(Ty::Void));
            }
            // A word of the memory that threads wait on: its value, a wait
            // while it has that value, and another value for it.
            "__seen" => ("i32.atomic.load", Ty::Int),
            "__park" => ("call $rt_park", Ty::Void),
            "__unpark" => ("call $rt_unpark", Ty::Void),
            // The memory that the modules of Node use, for one thread.
            "__enter" if self.threaded() => ("call $rt_alone", Ty::Void),
            "__leave" if self.threaded() => ("call $rt_shared", Ty::Void),
            "__enter" | "__leave" => return Ok(Some(Ty::Void)),
            // Takes what other threads posted; false if there was nothing.
            "__receive" if self.threaded() => return self.library_function(func, c.span, "__take").map(Some),
            "__receive" => ("i32.const 0", Ty::Bool),
            _ => return Ok(None),
        };
        self.impure(func);
        for a in &c.args {
            self.operand32(func, &a.expr)?;
        }
        func.emit(code);
        Ok(Some(ret))
    }

    fn library_function(&mut self, func: &mut Func, span: Span, name: &str) -> R<Ty> {
        let callee = ast::Expr::Ident(ast::Ident::new_no_ctxt(name.into(), span));
        self.call(func, &ast::CallExpr { span, callee: ast::Callee::Expr(Box::new(callee)), ..Default::default() })
    }

    /// What a thread runs: makes its own library state, then runs the
    /// function it was started for and all that this leaves to do.
    pub(super) fn thread_main(&mut self, vars: &[&'a ast::VarDecl]) -> R<Func> {
        let mut func = Func::new("$thread_main", Kind::Plain, Ty::Void);
        func.emit("call $rt_enter");
        for d in vars.iter().flat_map(|v| &v.decls) {
            let (name, ann) = self.binding(&d.name)?;
            let Some(init) = d.init.as_deref().filter(|_| name.starts_with("__") && !name.starts_with(SHARED)) else { continue };
            self.begin_body(&mut func, init);
            let ty = self.globals[&name];
            let got = self.expr_hint(&mut func, init, ann.or(Some(ty)))?;
            self.coerce(&mut func, d.span, ty, got)?;
            func.emit(&format!("global.set $g_{name}"));
        }
        self.library_function(&mut func, Span::default(), "__threadMain")?;
        self.effect(&mut func, &super::promises::run(Span::default()))?;
        self.library_function(&mut func, Span::default(), "__threadLeft")?;
        func.emit("call $rt_leave");
        Ok(func)
    }
}

/// The function that WASI starts threads with.
pub(super) fn start(uncaught: Option<&str>) -> String {
    let body = match uncaught {
        Some(f) => format!("(block $caught (result eqref) (try_table (catch $exc $caught) (call $thread_main)) (return))\n(call $f_{f})"),
        None => "(call $thread_main)".into(),
    };
    format!("(func (export \"wasi_thread_start\") (param i32 i32)\n{body})\n")
}

/// Whether `c` can be part of a name or keyword.
fn part(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphanumeric() || "_.$%#".contains(c))
}

/// Replaces keyword `from`, where it is not part of a longer one.
fn keyword(text: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(text.len() + text.len() / 8);
    let mut rest = text;
    while let Some(i) = rest.find(from) {
        let after = &rest[i + from.len()..];
        let whole = !part(rest[..i].chars().next_back()) && !part(after.chars().next());
        out.push_str(&rest[..i]);
        out.push_str(if whole { to } else { from });
        rest = after;
    }
    out.push_str(rest);
    out
}

/// `(struct ...)` and `(array ...)` in the types as `(shared (struct ...))`.
fn share_types(types: &str) -> String {
    let mut out = String::with_capacity(types.len() * 5 / 4);
    let mut rest = types;
    while let Some(i) = ["(struct", "(array"].iter().filter_map(|k| rest.find(k)).min() {
        let mut depth = 0;
        let end = rest[i..].char_indices().find_map(|(j, c)| {
            depth += i32::from(c == '(') - i32::from(c == ')');
            (depth == 0).then_some(i + j + 1)
        });
        let end = end.expect("the parentheses of a type match");
        out.push_str(&rest[..i]);
        out.push_str("(shared ");
        out.push_str(&rest[i..end]);
        out.push(')');
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// The module of `types` and `body` (imports first) with threads. `all`:
/// whether they share the program's variables, as `go` needs. `detect`:
/// whether it is an error if all threads wait. A worker may wait for ever.
pub(super) fn share(types: &str, body: &str, all: bool, detect: bool) -> (String, String) {
    let mut body = body.replace("(memory (export \"memory\") 1)", "(export \"memory\" (memory 0))");
    // Scratch and output are in the thread's own block.
    while let Some(i) = body.find(PLACE) {
        let from = i + PLACE.len();
        let end = from + body[from..].find(')').expect("a constant ends");
        let place = format!("(i32.add (global.get $rt_mem) (i32.const {}))", &body[from..end]);
        body.replace_range(i..=end, &place);
    }
    // Another thread may be reading the parts of a string while this one
    // joins them: they stay, and the joined text is there before it is seen.
    let joined = "local.get $s\n    local.get $out\n    struct.set $S 1\n    local.get $s\n    ref.null none\n    struct.set $S 2\n    local.get $s\n    ref.null none\n    struct.set $S 3\n";
    body = body.replace(joined, "atomic.fence\n    local.get $s\n    local.get $out\n    struct.set $S 1\n");
    // The program's variables.
    let mut lines = String::with_capacity(body.len());
    for l in body.split_inclusive('\n') {
        if l.starts_with("(type $G ") {
            lines.push_str(&share_types(l));
            continue;
        }
        // Literals are the same for all threads: whichever makes one first.
        if let Some(rest) = l.strip_prefix("(global $lit") {
            lines.push_str(&format!("(global $lit{}", rest.replacen("(mut ", "(shared mut ", 1)));
            continue;
        }
        if l == "(global $undef (ref $Und) (struct.new $Und))\n" {
            lines.push_str("(global $undef (shared (ref $Und)) (struct.new $Und))\n");
            continue;
        }
        if l == super::gaps::GLOBAL {
            lines.push_str("(global $hole (shared (ref $Und)) (struct.new $Und))\n");
            continue;
        }
        if l == super::begun::GIVEN {
            lines.push_str("(global $given (shared (ref $Und)) (struct.new $Und))\n");
            continue;
        }
        if l == super::NO_CHAR {
            lines.push_str(&l.replacen("(ref $S)", "(shared (ref $S))", 1));
            continue;
        }
        if let Some((name, rest)) = l.strip_prefix("(global $fo_").and_then(|r| r.split_once(" (ref ")) {
            lines.push_str(&format!("(global $fo_{name} (shared (ref {}", rest.replacen(')', "))", 1)));
            continue;
        }
        if l.starts_with("global.set $lit") {
            lines.push_str("atomic.fence\n");
        }
        match l.strip_prefix("(global $g_").and_then(|r| r.split_once(" (mut ")) {
            Some((name, rest)) if (all && !name.starts_with("__") && !name.contains(super::modules::OWN)) || name.starts_with(SHARED) => {
                lines.push_str(&format!("(global $g_{name} (shared mut {rest}"));
            }
            // Each thread's own: greent needs a constant for it to start with.
            // The declaration stores the real one.
            Some(_) => lines.push_str(&l.replace("(global.get $undef)", "(ref.null none)")),
            None => lines.push_str(l),
        }
    }
    let mut body = lines;
    body.push_str(&RUNTIME.replace("DETECT", if detect { "1" } else { "0" }));
    body.insert_str(0, "(import \"env\" \"memory\" (memory 1 65536 shared))\n(import \"wasi\" \"thread-spawn\" (func $rt_spawn (param i32) (result i32)))\n");
    let abstracts = |text: &str| {
        let text = keyword(text, "eqref", "(ref null (shared eq))");
        let text = keyword(&text, "nullref", "(ref null (shared none))");
        let text = keyword(&text, "i31ref", "(ref null (shared i31))");
        let text = text.replace("(ref null eq)", "(ref null (shared eq))").replace("(ref i31)", "(ref (shared i31))").replace("(ref struct)", "(ref (shared struct))");
        keyword(&text, "ref.i31", "ref.i31_shared").replace("ref.null none", "ref.null (shared none)")
    };
    (abstracts(&share_types(types)), abstracts(&body))
}
