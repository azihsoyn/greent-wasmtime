//! Strings: UTF-16 ropes. A string is a `$S` of its length, its code units
//! once flat, and the two strings it concatenates until then. `+` makes a
//! node; the first use that needs the code units flattens it in place.

use std::fmt::Write as _;

use swc_common::Span;
use swc_ecma_ast as ast;

use super::{Compiler, Func, Kind, R, Ty};

/// A concatenation at most this long is copied into a flat string at once.
const FLAT_CONCAT_MAX: u32 = 16;
/// The longest string, as in V8; a longer concatenation traps.
const MAX_LENGTH: u32 = (1 << 30) - 25;
/// Marks a `charCodeAt` in a loop until the loop's end (`loop_char_code`).
const READ_MARK: char = '\u{1}';
/// Marks the test of a loop that may have a `Counter` until the loop's end.
pub(super) const TEST_MARK: &str = "\u{2}";
/// The local holding the index of such a `charCodeAt`.
const READ_INDEX: &str = "$read_index";

/// The `charCodeAt`s on string locals in a loop being compiled: where the
/// loop's code starts, and each mark with its local.
pub(super) struct LoopReads {
    pub(super) at: usize,
    /// Each mark, its string local, and its index's local if the index is one.
    pub(super) reads: Vec<(usize, String, Option<String>)>,
    /// The loop's counter, once its body is known not to assign it.
    pub(super) counter: Option<Counter>,
    /// The test's code, in place of `TEST_MARK`, when the loop may have a counter.
    pub(super) test: Option<String>,
}

/// The counter of `for (let i = c; i < s.length; i++)`, with `c` a
/// non-negative literal and `s` a string local, in an integer version:
/// `0 <= i < s.length` in the body, as long as the body assigns neither.
pub(super) struct Counter {
    pub(super) var: String,
    pub(super) string: String,
}

/// Whether `code` sets the local `name`.
pub(super) fn assigns(code: &str, name: &str) -> bool {
    let mut words = code.split_whitespace();
    while let Some(w) = words.next() {
        if (w == "local.set" || w == "local.tee") && words.clone().next() == Some(name) {
            return true;
        }
    }
    false
}

impl Compiler<'_> {
    /// The string types, inside the module's recursive group.
    pub(super) fn string_types() -> &'static str {
        "(type $U (array (mut i16)))
(type $S (struct (field i32) (field (mut (ref null $U))) (field (mut (ref null $S))) (field (mut (ref null $S)))))
(type $SS (array (mut (ref null $S))))
"
    }

    /// A string literal: made on its first use, then kept in a global.
    pub(super) fn string_lit(&mut self, func: &mut Func, s: &ast::Str) -> Ty {
        let units: Vec<u16> = s.value.to_string_lossy().encode_utf16().collect();
        self.string_units(func, units)
    }

    /// The literal of these code units.
    pub(super) fn string_units(&mut self, func: &mut Func, units: Vec<u16>) -> Ty {
        let i = match self.lits.iter().position(|u| *u == units) {
            Some(i) => i,
            None => {
                self.lits.push(units);
                self.lits.len() - 1
            }
        };
        func.emit(&format!("call $lit{i}"));
        Ty::Str
    }

    /// The code units of `e` if it adds only string literals, as
    /// `"a" + "b"`: one literal then, made once.
    pub(super) fn const_string(e: &ast::Expr) -> Option<Vec<u16>> {
        match e {
            ast::Expr::Lit(ast::Lit::Str(s)) => Some(s.value.to_string_lossy().encode_utf16().collect()),
            ast::Expr::Paren(p) => Self::const_string(&p.expr),
            ast::Expr::Bin(b) if b.op == ast::BinaryOp::Add => {
                let mut units = Self::const_string(&b.left)?;
                units.extend(Self::const_string(&b.right)?);
                Some(units)
            }
            _ => None,
        }
    }

    /// `a + b` with string `a`; `b` must be a string too.
    pub(super) fn string_add(&mut self, func: &mut Func, span: Span, r: Ty, code: String) -> R<Ty> {
        if r != Ty::Str {
            return self.err(span, format!("only strings can be added to strings yet, not {}", self.tn(r)));
        }
        func.code.push_str(&code);
        func.emit("call $str_cat");
        Ok(Ty::Str)
    }

    /// `s.length`.
    pub(super) fn string_length(func: &mut Func) -> Ty {
        func.emit("struct.get $S 0");
        if func.kind == Kind::Int {
            return Ty::Int;
        }
        func.emit("f64.convert_i32_s");
        Ty::Num
    }

    /// `s.charCodeAt(i)`: NaN past either end, as in JavaScript.
    pub(super) fn string_method(&mut self, func: &mut Func, c: &ast::CallExpr, name: &ast::IdentName) -> R<Ty> {
        if &*name.sym != "charCodeAt" {
            return self.err(name.span, format!("string has no method `{}` yet", name.sym));
        }
        self.char_code_index(func, c)?;
        func.emit("call $str_code");
        Ok(Ty::Num)
    }

    /// The index argument of `charCodeAt`, as an i32.
    fn char_code_index(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<()> {
        let [arg] = c.args.as_slice() else {
            return self.err(c.span, "`charCodeAt` takes 1 argument");
        };
        match self.expr(func, &arg.expr)? {
            Ty::Int => {}
            // ToIntegerOrInfinity truncates and makes NaN 0; out of range
            // saturates, which stays out of range.
            Ty::Num => func.emit("i32.trunc_sat_f64_s"),
            t => return self.err(arg.expr_span(), format!("an index must be a number, not {}", self.tn(t))),
        }
        Ok(())
    }

    /// The counter of a `for` loop of the form `Counter` describes. Its init
    /// has been compiled, so the counter is in scope.
    pub(super) fn string_counter(&self, func: &Func, f: &ast::ForStmt) -> Option<Counter> {
        use ast::{BinaryOp, Expr, UpdateOp};
        if func.kind != Kind::Int {
            return None;
        }
        let Some(ast::VarDeclOrExpr::VarDecl(v)) = &f.init else { return None };
        let [d] = v.decls.as_slice() else { return None };
        let ast::Pat::Ident(name) = &d.name else { return None };
        if !super::int_literal(d.init.as_deref()?).is_some_and(|c| c >= 0) {
            return None;
        }
        let (var, Ty::Int, _) = func.local(&name.id.sym)? else { return None };
        let Expr::Bin(t) = super::strip(f.test.as_deref()?) else { return None };
        let Expr::Ident(i) = super::strip(&t.left) else { return None };
        let Expr::Member(m) = super::strip(&t.right) else { return None };
        let (Expr::Ident(s), ast::MemberProp::Ident(p)) = (&*m.obj, &m.prop) else { return None };
        let (string, Ty::Str, _) = func.local(&s.sym)? else { return None };
        let Expr::Update(u) = super::strip(f.update.as_deref()?) else { return None };
        let Expr::Ident(ui) = &*u.arg else { return None };
        let same = i.sym == name.id.sym && ui.sym == name.id.sym;
        (same && t.op == BinaryOp::Lt && &*p.sym == "length" && u.op == UpdateOp::PlusPlus)
            .then_some(Counter { var, string })
    }

    /// `s.charCodeAt(i)` on a string local inside a loop: a mark, which the
    /// loop's end replaces (`hoist_string_reads`), as it is only then known
    /// whether the loop assigns `s`.
    pub(super) fn loop_char_code(
        &mut self,
        func: &mut Func,
        c: &ast::CallExpr,
        m: &ast::MemberExpr,
        name: &ast::IdentName,
    ) -> R<Option<Ty>> {
        if &*name.sym != "charCodeAt" || func.loops.is_empty() {
            return Ok(None);
        }
        let ast::Expr::Ident(id) = &*m.obj else { return Ok(None) };
        let Some((local, Ty::Str, _)) = func.local(&id.sym) else { return Ok(None) };
        let index = match c.args.as_slice() {
            [a] if a.spread.is_none() => match &*a.expr {
                ast::Expr::Ident(i) => func.local(&i.sym).filter(|l| l.1 == Ty::Int).map(|l| l.0),
                _ => None,
            },
            _ => None,
        };
        let before = std::mem::take(&mut func.code);
        let done = self.char_code_index(func, c);
        let index_code = std::mem::replace(&mut func.code, before);
        done?;
        if assigns(&index_code, &local) {
            // The receiver is read before the index assigns it.
            func.emit(&format!("local.get {local}"));
            func.code.push_str(&index_code);
            func.emit("call $str_code");
            return Ok(Some(Ty::Num));
        }
        // Otherwise reading the receiver after the index changes nothing.
        func.code.push_str(&index_code);
        if !func.raw_locals.iter().any(|(l, _)| l == READ_INDEX) {
            func.raw_locals.push((READ_INDEX.into(), "i32".into()));
        }
        func.emit(&format!("local.set {READ_INDEX}"));
        let n = func.string_reads;
        func.string_reads += 1;
        func.emit(&format!("{READ_MARK}{n}{READ_MARK}"));
        func.loops.last_mut().expect("checked above").reads.push((n, local, index));
        Ok(Some(Ty::Num))
    }

    /// At the end of a loop: a string local the loop does not assign is
    /// flattened once before it, and its `charCodeAt`s read the code units
    /// directly; the others call `$str_code`.
    pub(super) fn hoist_string_reads(&self, func: &mut Func, reads: LoopReads) {
        if reads.reads.is_empty() && reads.test.is_none() {
            return;
        }
        let mut code = func.code.split_off(reads.at);
        let mut flats: Vec<(String, String)> = Vec::new();
        let mut hoist = String::new();
        if let Some(test) = &reads.test {
            let test = match &reads.counter {
                // The string is not assigned in the loop: its length is read once.
                Some(c) => {
                    let len = format!("$len{}", func.raw_locals.len());
                    func.raw_locals.push((len.clone(), "i32".into()));
                    let _ = writeln!(hoist, "local.get {}\nstruct.get $S 0\nlocal.set {len}", c.string);
                    format!("local.get {}\nlocal.get {len}\ni32.lt_s", c.var)
                }
                None => test.trim_end().to_string(),
            };
            code = code.replacen(TEST_MARK, &test, 1);
        }
        for (n, local, index) in reads.reads {
            let counted = reads.counter.as_ref().is_some_and(|c| c.string == local && Some(&c.var) == index.as_ref());
            let units = if assigns(&code, &local) {
                None
            } else if let Some((_, u)) = flats.iter().find(|(s, _)| *s == local) {
                Some(u.clone())
            } else {
                let u = format!("$flat{}", func.raw_locals.len());
                func.raw_locals.push((u.clone(), "(ref null $U)".into()));
                let _ = writeln!(hoist, "local.get {local}\ncall $str_flat\nlocal.set {u}");
                flats.push((local.clone(), u.clone()));
                Some(u)
            };
            let read = match units {
                // In bounds: the counter is below the length of the same string.
                Some(u) if counted => format!(
                    "local.get {u}\nlocal.get {READ_INDEX}\narray.get_u $U\nf64.convert_i32_u"
                ),
                Some(u) => format!(
                    "local.get {READ_INDEX}\nlocal.get {u}\narray.len\ni32.lt_u\nif (result f64)\nlocal.get {u}\nlocal.get {READ_INDEX}\narray.get_u $U\nf64.convert_i32_u\nelse\nf64.const nan\nend"
                ),
                None => format!("local.get {local}\nlocal.get {READ_INDEX}\ncall $str_code"),
            };
            code = code.replacen(&format!("{READ_MARK}{n}{READ_MARK}"), &read, 1);
        }
        func.code.push_str(&hoist);
        func.code.push_str(&code);
    }

    /// The literals' data and getters, and the string runtime.
    pub(super) fn string_runtime(&self) -> String {
        let mut out = String::new();
        let mut data = Vec::new();
        for (i, units) in self.lits.iter().enumerate() {
            let at = data.len();
            for u in units {
                data.extend_from_slice(&u.to_le_bytes());
            }
            let n = units.len();
            let _ = write!(
                out,
                "(global $lit{i} (mut (ref null $S)) (ref.null none))
(func $lit{i} (result (ref null $S))
global.get $lit{i}
ref.is_null
if
i32.const {n}
i32.const {at}
i32.const {n}
array.new_data $U $lits
ref.null none
ref.null none
struct.new $S
global.set $lit{i}
end
global.get $lit{i})
"
            );
        }
        let _ = writeln!(out, "(data $lits \"{}\")", super::escape(&data));
        out.push_str(&RUNTIME.replace("{FLAT_CONCAT_MAX}", &FLAT_CONCAT_MAX.to_string()).replace("{MAX_LENGTH}", &MAX_LENGTH.to_string()));
        out
    }
}

trait ExprSpan {
    fn expr_span(&self) -> Span;
}

impl ExprSpan for ast::ExprOrSpread {
    fn expr_span(&self) -> Span {
        swc_common::Spanned::span(&*self.expr)
    }
}

const RUNTIME: &str = r#"
;; The code units of $s, flattening it first: a walk with a stack of its own,
;; so ropes of any depth flatten, filling from the end.
(func $str_flat (param $s (ref null $S)) (result (ref $U))
  (local $out (ref null $U)) (local $f (ref null $U)) (local $stack (ref null $SS))
  (local $big (ref null $SS)) (local $sp i32) (local $pos i32) (local $t (ref null $S))
  (local $r (ref null $S)) (local $n i32)
  block $done (result (ref $U))
    local.get $s
    struct.get $S 1
    br_on_non_null $done
    local.get $s
    struct.get $S 0
    local.tee $pos
    array.new_default $U
    local.set $out
    local.get $s
    local.set $t
    ;; Appending makes ropes deep on the left; filling from the end walks
    ;; them without the stack, which holds only left children whose right
    ;; sibling is a node too.
    block $finished
      loop $walk
        local.get $t
        struct.get $S 1
        local.tee $f
        ref.is_null
        if
          local.get $t
          struct.get $S 3
          local.tee $r
          struct.get $S 1
          local.tee $f
          ref.is_null
          if
            local.get $stack
            ref.is_null
            if
              i32.const 8
              array.new_default $SS
              local.set $stack
            end
            local.get $sp
            local.get $stack
            array.len
            i32.eq
            if
              local.get $sp
              i32.const 1
              i32.shl
              array.new_default $SS
              local.tee $big
              i32.const 0
              local.get $stack
              i32.const 0
              local.get $sp
              array.copy $SS $SS
              local.get $big
              local.set $stack
            end
            local.get $stack
            local.get $sp
            local.get $t
            struct.get $S 2
            array.set $SS
            local.get $sp
            i32.const 1
            i32.add
            local.set $sp
            local.get $r
            local.set $t
            br $walk
          end
          local.get $out
          local.get $pos
          local.get $r
          struct.get $S 0
          local.tee $n
          i32.sub
          local.tee $pos
          local.get $f
          i32.const 0
          local.get $n
          array.copy $U $U
          local.get $t
          struct.get $S 2
          local.set $t
          br $walk
        end
        local.get $out
        local.get $pos
        local.get $t
        struct.get $S 0
        local.tee $n
        i32.sub
        local.tee $pos
        local.get $f
        i32.const 0
        local.get $n
        array.copy $U $U
        local.get $sp
        i32.eqz
        br_if $finished
        local.get $stack
        local.get $sp
        i32.const 1
        i32.sub
        local.tee $sp
        array.get $SS
        local.set $t
        br $walk
      end
    end
    local.get $s
    local.get $out
    struct.set $S 1
    local.get $s
    ref.null none
    struct.set $S 2
    local.get $s
    ref.null none
    struct.set $S 3
    local.get $out
    ref.as_non_null
  end)

(func $str_cat (param $a (ref null $S)) (param $b (ref null $S)) (result (ref null $S))
  (local $la i32) (local $lb i32) (local $n i32) (local $u (ref null $U))
  local.get $a
  struct.get $S 0
  local.tee $la
  i32.eqz
  if
    local.get $b
    return
  end
  local.get $b
  struct.get $S 0
  local.tee $lb
  i32.eqz
  if
    local.get $a
    return
  end
  local.get $la
  local.get $lb
  i32.add
  local.tee $n
  i32.const {MAX_LENGTH}
  i32.gt_u
  if
    unreachable
  end
  local.get $n
  i32.const {FLAT_CONCAT_MAX}
  i32.le_u
  if
    local.get $n
    array.new_default $U
    local.tee $u
    i32.const 0
    local.get $a
    call $str_flat
    i32.const 0
    local.get $la
    array.copy $U $U
    local.get $u
    local.get $la
    local.get $b
    call $str_flat
    i32.const 0
    local.get $lb
    array.copy $U $U
    local.get $n
    local.get $u
    ref.null none
    ref.null none
    struct.new $S
    return
  end
  local.get $n
  ref.null none
  local.get $a
  local.get $b
  struct.new $S)

(func $str_eq (param $a (ref null $S)) (param $b (ref null $S)) (result i32)
  (local $n i32) (local $x (ref null $U)) (local $y (ref null $U)) (local $i i32)
  local.get $a
  local.get $b
  ref.eq
  if
    i32.const 1
    return
  end
  local.get $a
  struct.get $S 0
  local.tee $n
  local.get $b
  struct.get $S 0
  i32.ne
  if
    i32.const 0
    return
  end
  local.get $a
  call $str_flat
  local.set $x
  local.get $b
  call $str_flat
  local.set $y
  block $diff
    loop $l
      local.get $i
      local.get $n
      i32.ge_u
      if
        i32.const 1
        return
      end
      local.get $x
      local.get $i
      array.get_u $U
      local.get $y
      local.get $i
      array.get_u $U
      i32.ne
      br_if $diff
      local.get $i
      i32.const 1
      i32.add
      local.set $i
      br $l
    end
  end
  i32.const 0)

(func $str_code (param $s (ref null $S)) (param $i i32) (result f64)
  local.get $i
  local.get $s
  struct.get $S 0
  i32.ge_u
  if
    f64.const nan
    return
  end
  ;; A flat string is read here, so that callers inline this.
  block $rope
    local.get $s
    struct.get $S 1
    br_on_null $rope
    local.get $i
    array.get_u $U
    f64.convert_i32_u
    return
  end
  local.get $s
  call $str_flat
  local.get $i
  array.get_u $U
  f64.convert_i32_u)

;; Writes $s as UTF-8; a lone surrogate becomes U+FFFD, as Node writes it.
(func $str_print (param $s (ref null $S))
  (local $u (ref null $U)) (local $n i32) (local $i i32) (local $c i32) (local $d i32)
  local.get $s
  call $str_flat
  local.set $u
  local.get $s
  struct.get $S 0
  local.set $n
  block $end
    loop $l
      local.get $i
      local.get $n
      i32.ge_u
      br_if $end
      local.get $u
      local.get $i
      array.get_u $U
      local.set $c
      local.get $i
      i32.const 1
      i32.add
      local.set $i
      local.get $c
      i32.const 0xF800
      i32.and
      i32.const 0xD800
      i32.eq
      if
        i32.const 0xFFFD
        local.set $d
        local.get $c
        i32.const 0xDC00
        i32.lt_u
        local.get $i
        local.get $n
        i32.lt_u
        i32.and
        if
          local.get $u
          local.get $i
          array.get_u $U
          local.tee $d
          i32.const 0xFC00
          i32.and
          i32.const 0xDC00
          i32.eq
          if
            local.get $c
            i32.const 0xD800
            i32.sub
            i32.const 10
            i32.shl
            local.get $d
            i32.const 0xDC00
            i32.sub
            i32.or
            i32.const 0x10000
            i32.add
            local.set $d
            local.get $i
            i32.const 1
            i32.add
            local.set $i
          else
            i32.const 0xFFFD
            local.set $d
          end
        end
        local.get $d
        local.set $c
      end
      local.get $c
      call $str_utf8
      br $l
    end
  end)

(func $str_utf8 (param $c i32)
  local.get $c
  i32.const 0x80
  i32.lt_u
  if
    local.get $c
    call $rt_ch
    return
  end
  local.get $c
  i32.const 0x800
  i32.lt_u
  if
    local.get $c
    i32.const 6
    i32.shr_u
    i32.const 0xC0
    i32.or
    call $rt_ch
  else
    local.get $c
    i32.const 0x10000
    i32.lt_u
    if
      local.get $c
      i32.const 12
      i32.shr_u
      i32.const 0xE0
      i32.or
      call $rt_ch
    else
      local.get $c
      i32.const 18
      i32.shr_u
      i32.const 0xF0
      i32.or
      call $rt_ch
      local.get $c
      i32.const 12
      i32.shr_u
      i32.const 0x3F
      i32.and
      i32.const 0x80
      i32.or
      call $rt_ch
    end
    local.get $c
    i32.const 6
    i32.shr_u
    i32.const 0x3F
    i32.and
    i32.const 0x80
    i32.or
    call $rt_ch
  end
  local.get $c
  i32.const 0x3F
  i32.and
  i32.const 0x80
  i32.or
  call $rt_ch)
"#;
