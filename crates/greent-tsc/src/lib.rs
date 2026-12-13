//! Compiles typed TypeScript ahead of time to WebAssembly.
//!
//! This first step covers `number` and `boolean`: top-level functions with
//! annotated parameters and return types, top-level variables, `if`, loops,
//! arithmetic and comparisons, `console.log` and `performance.now()`.
//! `number` is an f64. Anything else is an error that names the construct, so
//! a program either compiles whole or runs on QuickJS.

use std::collections::HashMap;
use std::fmt::Write;

use swc_common::{FileName, SourceMap, Span, Spanned, sync::Lrc};
use swc_ecma_ast as ast;
use swc_ecma_parser::{Parser, StringInput, Syntax, TsSyntax};

const RUNTIME: &str = include_str!("runtime.wat");
/// Where string literals start in memory (after the runtime's own data).
const STRING_BASE: u32 = 8224;
/// The runtime's memory is one page; strings must fit in it.
const STRING_LIMIT: u32 = 65536;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ty {
    Num,
    Bool,
    Void,
}

impl Ty {
    fn wasm(self) -> &'static str {
        match self {
            Ty::Num => "f64",
            Ty::Bool => "i32",
            Ty::Void => "",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Ty::Num => "number",
            Ty::Bool => "boolean",
            Ty::Void => "void",
        }
    }
}

#[derive(Clone)]
struct Sig {
    params: Vec<Ty>,
    ret: Ty,
}

/// The WebAssembly text for `source`.
pub fn compile_to_wat(filename: &str, source: &str) -> Result<String, String> {
    let cm: Lrc<SourceMap> = Default::default();
    let fm = cm.new_source_file(Lrc::new(FileName::Custom(filename.into())), source.to_string());
    let syntax = Syntax::Typescript(TsSyntax::default());
    let mut parser = Parser::new(syntax, StringInput::from(&*fm), None);
    let module = parser.parse_module();
    let errors = parser.take_errors();
    let at = |span: Span| {
        let loc = cm.lookup_char_pos(span.lo);
        format!("{filename}:{}:{}", loc.line, loc.col_display + 1)
    };
    if let Some(e) = errors.first() {
        return Err(format!("{}: {}", at(e.span()), e.kind().msg()));
    }
    let module = module.map_err(|e| format!("{}: {}", at(e.span()), e.kind().msg()))?;
    Compiler { at: &at, fns: HashMap::new(), globals: HashMap::new(), strings: Vec::new() }.module(&module)
}

/// The WebAssembly binary for `source`.
pub fn compile(filename: &str, source: &str) -> Result<Vec<u8>, String> {
    let text = compile_to_wat(filename, source)?;
    let wasm = wat::parse_str(&text).map_err(|e| format!("{filename}: the generated module is invalid: {e}"))?;
    wasmparser::Validator::new()
        .validate_all(&wasm)
        .map_err(|e| format!("{filename}: the generated module is invalid: {e}"))?;
    Ok(wasm)
}

struct Compiler<'a> {
    at: &'a dyn Fn(Span) -> String,
    fns: HashMap<String, Sig>,
    globals: HashMap<String, Ty>,
    strings: Vec<u8>,
}

/// What a `br` can target.
#[derive(PartialEq)]
enum Label {
    Break,
    Continue,
    Other,
}

struct Func {
    ret: Ty,
    locals: Vec<(String, Ty)>,
    scopes: Vec<HashMap<String, (String, Ty)>>,
    labels: Vec<Label>,
    code: String,
}

impl Func {
    fn new(ret: Ty) -> Func {
        Func { ret, locals: Vec::new(), scopes: vec![HashMap::new()], labels: Vec::new(), code: String::new() }
    }

    fn emit(&mut self, s: &str) {
        self.code.push_str(s);
        self.code.push('\n');
    }

    fn declare(&mut self, name: &str, ty: Ty) -> String {
        let wasm = format!("$v{}_{}", self.locals.len(), name);
        self.locals.push((wasm.clone(), ty));
        self.scopes.last_mut().unwrap().insert(name.to_string(), (wasm.clone(), ty));
        wasm
    }

    fn local(&self, name: &str) -> Option<(String, Ty)> {
        self.scopes.iter().rev().find_map(|s| s.get(name).cloned())
    }

    fn br_depth(&self, kind: Label) -> Option<usize> {
        self.labels.iter().rev().position(|l| *l == kind)
    }
}

enum Var {
    Local(String),
    Global(String),
}

type R<T> = Result<T, String>;

impl Compiler<'_> {
    fn err<T>(&self, span: Span, msg: impl std::fmt::Display) -> R<T> {
        Err(format!("{}: {msg}", (self.at)(span)))
    }

    fn module(mut self, module: &ast::Module) -> R<String> {
        let mut stmts = Vec::new();
        for item in &module.body {
            match item {
                ast::ModuleItem::Stmt(s) => stmts.push(s),
                ast::ModuleItem::ModuleDecl(d) => return self.err(d.span(), "imports and exports are not supported yet"),
            }
        }
        // Signatures first, so calls may come before the declaration.
        for s in &stmts {
            if let ast::Stmt::Decl(ast::Decl::Fn(f)) = s {
                let sig = self.signature(&f.function)?;
                if self.fns.insert(f.ident.sym.to_string(), sig).is_some() {
                    return self.err(f.ident.span, format!("`{}` is declared twice", f.ident.sym));
                }
            }
        }
        // Top-level variables are globals; their types come from annotations
        // or from compiling the initializer, in order.
        let mut start = Func::new(Ty::Void);
        let mut globals = String::new();
        for s in &stmts {
            match s {
                ast::Stmt::Decl(ast::Decl::Fn(_)) => {}
                ast::Stmt::Decl(ast::Decl::Var(v)) => {
                    for d in &v.decls {
                        let (name, ann) = self.binding(&d.name)?;
                        if self.globals.contains_key(&name) || self.fns.contains_key(&name) {
                            return self.err(d.span, format!("`{name}` is declared twice"));
                        }
                        let ty = match &d.init {
                            Some(init) => {
                                let ty = self.expr(&mut start, init)?;
                                self.check(init.span(), ann.unwrap_or(ty), ty)?;
                                ty
                            }
                            None => self.default_value(&mut start, d.span, ann)?,
                        };
                        let _ = writeln!(globals, "(global $g_{name} (mut {0}) ({0}.const 0))", ty.wasm());
                        start.emit(&format!("global.set $g_{name}"));
                        self.globals.insert(name, ty);
                    }
                }
                s => self.stmt(&mut start, s)?,
            }
        }
        let mut out = String::from("(module\n");
        out.push_str(RUNTIME);
        out.push_str(&globals);
        for s in &stmts {
            if let ast::Stmt::Decl(ast::Decl::Fn(f)) = s {
                out.push_str(&self.function(&f.ident.sym, &f.function)?);
            }
        }
        start.emit("call $rt_flush");
        out.push_str(&render("(export \"_start\")", "_start", &[], &start));
        if STRING_BASE as usize + self.strings.len() > STRING_LIMIT as usize {
            return Err("the string literals do not fit in memory".into());
        }
        let _ = writeln!(out, "(data (i32.const {STRING_BASE}) \"{}\")", escape(&self.strings));
        out.push_str(")\n");
        Ok(out)
    }

    fn binding(&self, pat: &ast::Pat) -> R<(String, Option<Ty>)> {
        match pat {
            ast::Pat::Ident(b) => {
                let ann = match &b.type_ann {
                    Some(t) => Some(self.ty(&t.type_ann)?),
                    None => None,
                };
                Ok((b.id.sym.to_string(), ann))
            }
            p => self.err(p.span(), "only plain names can be declared"),
        }
    }

    fn ty(&self, t: &ast::TsType) -> R<Ty> {
        use ast::TsKeywordTypeKind as K;
        match t {
            ast::TsType::TsKeywordType(k) => match k.kind {
                K::TsNumberKeyword => Ok(Ty::Num),
                K::TsBooleanKeyword => Ok(Ty::Bool),
                K::TsVoidKeyword => Ok(Ty::Void),
                _ => self.err(k.span, "only `number`, `boolean` and `void` are supported yet"),
            },
            t => self.err(t.span(), "only `number`, `boolean` and `void` are supported yet"),
        }
    }

    fn signature(&self, f: &ast::Function) -> R<Sig> {
        if f.is_async || f.is_generator {
            return self.err(f.span, "async functions and generators are not supported yet");
        }
        let mut params = Vec::new();
        for p in &f.params {
            match self.binding(&p.pat)? {
                (_, Some(ty)) if ty != Ty::Void => params.push(ty),
                _ => return self.err(p.span, "a parameter needs a `number` or `boolean` type"),
            }
        }
        let ret = match &f.return_type {
            Some(t) => self.ty(&t.type_ann)?,
            None => return self.err(f.span, "a function needs a return type"),
        };
        Ok(Sig { params, ret })
    }

    fn function(&mut self, name: &str, f: &ast::Function) -> R<String> {
        let ret = self.fns[name].ret;
        let mut func = Func::new(ret);
        let mut params = Vec::new();
        for p in &f.params {
            let (pname, ty) = self.binding(&p.pat)?;
            let wasm = format!("$p_{pname}");
            func.scopes[0].insert(pname, (wasm.clone(), ty.unwrap()));
            params.push((wasm, ty.unwrap()));
        }
        let Some(body) = &f.body else {
            return self.err(f.span, "a function needs a body");
        };
        func.scopes.push(HashMap::new());
        for s in &body.stmts {
            self.stmt(&mut func, s)?;
        }
        if ret != Ty::Void {
            // Every path returned; the validator does not know that.
            func.emit("unreachable");
        }
        Ok(render("", &format!("f_{name}"), &params, &func))
    }

    fn default_value(&self, func: &mut Func, span: Span, ann: Option<Ty>) -> R<Ty> {
        match ann {
            Some(Ty::Num) => func.emit("f64.const 0"),
            Some(Ty::Bool) => func.emit("i32.const 0"),
            _ => return self.err(span, "a variable without a value needs a `number` or `boolean` type"),
        }
        Ok(ann.unwrap())
    }

    fn check(&self, span: Span, want: Ty, got: Ty) -> R<()> {
        if want == got {
            Ok(())
        } else {
            self.err(span, format!("expected {}, found {}", want.name(), got.name()))
        }
    }

    fn stmt(&mut self, func: &mut Func, s: &ast::Stmt) -> R<()> {
        use ast::Stmt as S;
        match s {
            S::Empty(_) => {}
            S::Block(b) => {
                func.scopes.push(HashMap::new());
                for s in &b.stmts {
                    self.stmt(func, s)?;
                }
                func.scopes.pop();
            }
            S::Decl(ast::Decl::Var(v)) => {
                for d in &v.decls {
                    let (name, ann) = self.binding(&d.name)?;
                    let ty = match &d.init {
                        Some(init) => {
                            let ty = self.expr(func, init)?;
                            self.check(init.span(), ann.unwrap_or(ty), ty)?;
                            ty
                        }
                        None => self.default_value(func, d.span, ann)?,
                    };
                    let wasm = func.declare(&name, ty);
                    func.emit(&format!("local.set {wasm}"));
                }
            }
            S::Decl(d) => return self.err(d.span(), "only top-level functions are supported yet"),
            S::Return(r) => {
                match (&r.arg, func.ret) {
                    (None, Ty::Void) => {}
                    (Some(e), ret) if ret != Ty::Void => {
                        let ty = self.expr(func, e)?;
                        self.check(e.span(), ret, ty)?;
                    }
                    _ => return self.err(r.span, format!("this function returns {}", func.ret.name())),
                }
                func.emit("return");
            }
            S::If(i) => {
                self.cond(func, &i.test)?;
                func.emit("if");
                func.labels.push(Label::Other);
                self.stmt(func, &i.cons)?;
                if let Some(alt) = &i.alt {
                    func.emit("else");
                    self.stmt(func, alt)?;
                }
                func.labels.pop();
                func.emit("end");
            }
            S::While(w) => self.lp(func, None, Some(&w.test), None, &w.body)?,
            S::For(f) => {
                func.scopes.push(HashMap::new());
                match &f.init {
                    Some(ast::VarDeclOrExpr::VarDecl(v)) => self.stmt(func, &S::Decl(ast::Decl::Var(v.clone())))?,
                    Some(ast::VarDeclOrExpr::Expr(e)) => self.effect(func, e)?,
                    None => {}
                }
                self.lp(func, None, f.test.as_deref(), f.update.as_deref(), &f.body)?;
                func.scopes.pop();
            }
            S::DoWhile(d) => self.lp(func, Some(&d.test), None, None, &d.body)?,
            S::Break(b) => {
                if b.label.is_some() {
                    return self.err(b.span, "labels are not supported yet");
                }
                let Some(depth) = func.br_depth(Label::Break) else { return self.err(b.span, "`break` outside a loop") };
                func.emit(&format!("br {depth}"));
            }
            S::Continue(c) => {
                if c.label.is_some() {
                    return self.err(c.span, "labels are not supported yet");
                }
                let Some(depth) = func.br_depth(Label::Continue) else {
                    return self.err(c.span, "`continue` outside a loop");
                };
                func.emit(&format!("br {depth}"));
            }
            S::Expr(e) => self.effect(func, &e.expr)?,
            s => return self.err(s.span(), "this statement is not supported yet"),
        }
        Ok(())
    }

    /// A loop: `test` before each pass (`while`, `for`) or `post_test` after
    /// it (`do`), then `update` after the body and after `continue`.
    fn lp(
        &mut self,
        func: &mut Func,
        post_test: Option<&ast::Expr>,
        test: Option<&ast::Expr>,
        update: Option<&ast::Expr>,
        body: &ast::Stmt,
    ) -> R<()> {
        func.emit("block");
        func.labels.push(Label::Break);
        func.emit("loop");
        func.labels.push(Label::Other);
        if let Some(t) = test {
            self.cond(func, t)?;
            func.emit("i32.eqz");
            func.emit("br_if 1");
        }
        func.emit("block");
        func.labels.push(Label::Continue);
        self.stmt(func, body)?;
        func.labels.pop();
        func.emit("end");
        if let Some(u) = update {
            self.effect(func, u)?;
        }
        match post_test {
            Some(t) => {
                self.cond(func, t)?;
                func.emit("br_if 0");
            }
            None => func.emit("br 0"),
        }
        func.labels.pop();
        func.emit("end");
        func.labels.pop();
        func.emit("end");
        Ok(())
    }

    /// An expression evaluated for its effect.
    fn effect(&mut self, func: &mut Func, e: &ast::Expr) -> R<()> {
        match e {
            ast::Expr::Assign(a) => self.assign(func, a, false).map(drop),
            ast::Expr::Update(u) => self.update(func, u, false).map(drop),
            ast::Expr::Call(c) if is_member(&c.callee, "console", "log") => self.console_log(func, c),
            ast::Expr::Paren(p) => self.effect(func, &p.expr),
            ast::Expr::Seq(s) => s.exprs.iter().try_for_each(|e| self.effect(func, e)),
            e => {
                if self.expr(func, e)? != Ty::Void {
                    func.emit("drop");
                }
                Ok(())
            }
        }
    }

    /// A condition as an i32: JS truthiness for numbers (not 0 and not NaN).
    fn cond(&mut self, func: &mut Func, e: &ast::Expr) -> R<()> {
        match self.expr(func, e)? {
            Ty::Bool => {}
            Ty::Num => {
                func.emit("f64.abs");
                func.emit("f64.const 0");
                func.emit("f64.gt");
            }
            Ty::Void => return self.err(e.span(), "a void value is not a condition"),
        }
        Ok(())
    }

    fn var(&self, func: &Func, span: Span, name: &str) -> R<(Var, Ty)> {
        if let Some((wasm, ty)) = func.local(name) {
            return Ok((Var::Local(wasm), ty));
        }
        if let Some(&ty) = self.globals.get(name) {
            return Ok((Var::Global(format!("$g_{name}")), ty));
        }
        self.err(span, format!("`{name}` is not declared"))
    }

    fn get(func: &mut Func, v: &Var) {
        match v {
            Var::Local(n) => func.emit(&format!("local.get {n}")),
            Var::Global(n) => func.emit(&format!("global.get {n}")),
        }
    }

    /// Stores the value on the stack; with `keep`, leaves it there too.
    fn set(func: &mut Func, v: &Var, keep: bool) {
        match (v, keep) {
            (Var::Local(n), false) => func.emit(&format!("local.set {n}")),
            (Var::Local(n), true) => func.emit(&format!("local.tee {n}")),
            (Var::Global(n), false) => func.emit(&format!("global.set {n}")),
            (Var::Global(n), true) => {
                func.emit(&format!("global.set {n}"));
                func.emit(&format!("global.get {n}"));
            }
        }
    }

    fn assign(&mut self, func: &mut Func, a: &ast::AssignExpr, keep: bool) -> R<Ty> {
        use ast::AssignOp as A;
        let Some(ident) = a.left.as_ident() else {
            return self.err(a.left.span(), "only variables can be assigned yet");
        };
        let (var, ty) = self.var(func, ident.span, &ident.sym)?;
        let op = match a.op {
            A::Assign => None,
            A::AddAssign => Some("f64.add"),
            A::SubAssign => Some("f64.sub"),
            A::MulAssign => Some("f64.mul"),
            A::DivAssign => Some("f64.div"),
            A::ModAssign => Some("call $rt_rem"),
            _ => return self.err(a.span, "this assignment operator is not supported yet"),
        };
        if op.is_some() {
            self.check(ident.span, Ty::Num, ty)?;
            Self::get(func, &var);
        }
        let got = self.expr(func, &a.right)?;
        self.check(a.right.span(), ty, got)?;
        if let Some(op) = op {
            func.emit(op);
        }
        Self::set(func, &var, keep);
        Ok(ty)
    }

    fn update(&mut self, func: &mut Func, u: &ast::UpdateExpr, keep: bool) -> R<Ty> {
        let ast::Expr::Ident(ident) = &*u.arg else {
            return self.err(u.span, "only variables can be incremented yet");
        };
        let (var, ty) = self.var(func, ident.span, &ident.sym)?;
        self.check(ident.span, Ty::Num, ty)?;
        let op = if u.op == ast::UpdateOp::PlusPlus { "f64.add" } else { "f64.sub" };
        Self::get(func, &var);
        if keep && !u.prefix {
            // The old value stays below the new one.
            Self::get(func, &var);
        }
        func.emit("f64.const 1");
        func.emit(op);
        Self::set(func, &var, keep && u.prefix);
        Ok(Ty::Num)
    }

    fn console_log(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<()> {
        for (i, arg) in c.args.iter().enumerate() {
            if arg.spread.is_some() {
                return self.err(arg.span(), "spread arguments are not supported yet");
            }
            if i > 0 {
                func.emit("i32.const 32");
                func.emit("call $rt_ch");
            }
            if let ast::Expr::Lit(ast::Lit::Str(s)) = &*arg.expr {
                let bytes = s.value.to_string_lossy().into_owned().into_bytes();
                let at = STRING_BASE + self.strings.len() as u32;
                self.strings.extend_from_slice(&bytes);
                func.emit(&format!("i32.const {at}"));
                func.emit(&format!("i32.const {}", bytes.len()));
                func.emit("call $rt_str");
                continue;
            }
            match self.expr(func, &arg.expr)? {
                Ty::Num => func.emit("call $rt_num"),
                Ty::Bool => func.emit("call $rt_bool"),
                Ty::Void => return self.err(arg.span(), "a void value cannot be printed"),
            }
        }
        func.emit("i32.const 10");
        func.emit("call $rt_ch");
        func.emit("call $rt_flush");
        Ok(())
    }

    fn expr(&mut self, func: &mut Func, e: &ast::Expr) -> R<Ty> {
        use ast::Expr as E;
        match e {
            E::Lit(ast::Lit::Num(n)) => {
                func.emit(&format!("f64.const {}", f64_text(n.value)));
                Ok(Ty::Num)
            }
            E::Lit(ast::Lit::Bool(b)) => {
                func.emit(if b.value { "i32.const 1" } else { "i32.const 0" });
                Ok(Ty::Bool)
            }
            E::Ident(i) if &*i.sym == "Infinity" && func.local("Infinity").is_none() => {
                func.emit("f64.const inf");
                Ok(Ty::Num)
            }
            E::Ident(i) if &*i.sym == "NaN" && func.local("NaN").is_none() => {
                func.emit("f64.const nan");
                Ok(Ty::Num)
            }
            E::Ident(i) => {
                let (var, ty) = self.var(func, i.span, &i.sym)?;
                Self::get(func, &var);
                Ok(ty)
            }
            E::Paren(p) => self.expr(func, &p.expr),
            E::Assign(a) => self.assign(func, a, true),
            E::Update(u) => self.update(func, u, true),
            E::Unary(u) => self.unary(func, u),
            E::Bin(b) => self.binary(func, b),
            E::Cond(c) => {
                self.cond(func, &c.test)?;
                // The result type is the consequent's, known once it is compiled.
                let before = std::mem::take(&mut func.code);
                let ty = self.expr(func, &c.cons)?;
                let cons = std::mem::replace(&mut func.code, before);
                if ty == Ty::Void {
                    return self.err(c.cons.span(), "a void value has no result");
                }
                func.emit(&format!("if (result {})", ty.wasm()));
                func.code.push_str(&cons);
                func.emit("else");
                let alt = self.expr(func, &c.alt)?;
                self.check(c.alt.span(), ty, alt)?;
                func.emit("end");
                Ok(ty)
            }
            E::Call(c) => self.call(func, c),
            E::Seq(s) => {
                let (last, rest) = s.exprs.split_last().unwrap();
                for e in rest {
                    self.effect(func, e)?;
                }
                self.expr(func, last)
            }
            E::TsAs(a) => {
                let want = self.ty(&a.type_ann)?;
                let got = self.expr(func, &a.expr)?;
                self.check(a.span, want, got)?;
                Ok(got)
            }
            E::TsNonNull(n) => self.expr(func, &n.expr),
            e => self.err(e.span(), "this expression is not supported yet"),
        }
    }

    fn unary(&mut self, func: &mut Func, u: &ast::UnaryExpr) -> R<Ty> {
        use ast::UnaryOp as U;
        match u.op {
            U::Minus => {
                let ty = self.expr(func, &u.arg)?;
                self.check(u.arg.span(), Ty::Num, ty)?;
                func.emit("f64.neg");
                Ok(Ty::Num)
            }
            U::Plus => {
                let ty = self.expr(func, &u.arg)?;
                self.check(u.arg.span(), Ty::Num, ty)?;
                Ok(Ty::Num)
            }
            U::Bang => {
                self.cond(func, &u.arg)?;
                func.emit("i32.eqz");
                Ok(Ty::Bool)
            }
            _ => self.err(u.span, "this operator is not supported yet"),
        }
    }

    fn binary(&mut self, func: &mut Func, b: &ast::BinExpr) -> R<Ty> {
        use ast::BinaryOp as B;
        if matches!(b.op, B::LogicalAnd | B::LogicalOr) {
            // On booleans only: `a && b` as `if a then b else false`.
            let l = self.expr(func, &b.left)?;
            self.check(b.left.span(), Ty::Bool, l)?;
            func.emit("if (result i32)");
            if b.op == B::LogicalAnd {
                let r = self.expr(func, &b.right)?;
                self.check(b.right.span(), Ty::Bool, r)?;
                func.emit("else");
                func.emit("i32.const 0");
            } else {
                func.emit("i32.const 1");
                func.emit("else");
                let r = self.expr(func, &b.right)?;
                self.check(b.right.span(), Ty::Bool, r)?;
            }
            func.emit("end");
            return Ok(Ty::Bool);
        }
        let l = self.expr(func, &b.left)?;
        let r = self.expr(func, &b.right)?;
        if l != r {
            return self.err(b.span, format!("`{}` on {} and {}", b.op.as_str(), l.name(), r.name()));
        }
        let (op, ty) = match (b.op, l) {
            (B::Add, Ty::Num) => ("f64.add", Ty::Num),
            (B::Sub, Ty::Num) => ("f64.sub", Ty::Num),
            (B::Mul, Ty::Num) => ("f64.mul", Ty::Num),
            (B::Div, Ty::Num) => ("f64.div", Ty::Num),
            (B::Mod, Ty::Num) => ("call $rt_rem", Ty::Num),
            (B::Lt, Ty::Num) => ("f64.lt", Ty::Bool),
            (B::LtEq, Ty::Num) => ("f64.le", Ty::Bool),
            (B::Gt, Ty::Num) => ("f64.gt", Ty::Bool),
            (B::GtEq, Ty::Num) => ("f64.ge", Ty::Bool),
            (B::EqEqEq | B::EqEq, Ty::Num) => ("f64.eq", Ty::Bool),
            (B::NotEqEq | B::NotEq, Ty::Num) => ("f64.ne", Ty::Bool),
            (B::EqEqEq | B::EqEq, Ty::Bool) => ("i32.eq", Ty::Bool),
            (B::NotEqEq | B::NotEq, Ty::Bool) => ("i32.ne", Ty::Bool),
            _ => return self.err(b.span, format!("`{}` on {} is not supported yet", b.op.as_str(), l.name())),
        };
        func.emit(op);
        Ok(ty)
    }

    fn call(&mut self, func: &mut Func, c: &ast::CallExpr) -> R<Ty> {
        let callee = match &c.callee {
            ast::Callee::Expr(e) => e,
            _ => return self.err(c.span, "this call is not supported yet"),
        };
        if is_member(&c.callee, "performance", "now") && c.args.is_empty() {
            func.emit("call $rt_now");
            return Ok(Ty::Num);
        }
        if let Some(m) = math_member(callee) {
            let (arity, op) = match m {
                "floor" => (1, "f64.floor"),
                "ceil" => (1, "f64.ceil"),
                "trunc" => (1, "f64.trunc"),
                "sqrt" => (1, "f64.sqrt"),
                "abs" => (1, "f64.abs"),
                "min" => (2, "f64.min"),
                "max" => (2, "f64.max"),
                _ => return self.err(c.span, format!("`Math.{m}` is not supported yet")),
            };
            if c.args.len() != arity {
                return self.err(c.span, format!("`Math.{m}` takes {arity} arguments here"));
            }
            for a in &c.args {
                let ty = self.expr(func, &a.expr)?;
                self.check(a.span(), Ty::Num, ty)?;
            }
            func.emit(op);
            return Ok(Ty::Num);
        }
        let ast::Expr::Ident(name) = &**callee else {
            return self.err(c.span, "only calls to top-level functions are supported yet");
        };
        let Some(sig) = self.fns.get(&*name.sym) else {
            return self.err(name.span, format!("`{}` is not a function", name.sym));
        };
        let (params, ret) = (sig.params.clone(), sig.ret);
        if params.len() != c.args.len() {
            return self.err(c.span, format!("`{}` takes {} arguments", name.sym, params.len()));
        }
        for (a, want) in c.args.iter().zip(params) {
            let got = self.expr(func, &a.expr)?;
            self.check(a.span(), want, got)?;
        }
        func.emit(&format!("call $f_{}", name.sym));
        Ok(ret)
    }
}

fn is_member(callee: &ast::Callee, object: &str, prop: &str) -> bool {
    let ast::Callee::Expr(e) = callee else { return false };
    let ast::Expr::Member(m) = &**e else { return false };
    matches!(&*m.obj, ast::Expr::Ident(o) if &*o.sym == object)
        && matches!(&m.prop, ast::MemberProp::Ident(p) if &*p.sym == prop)
}

fn math_member(e: &ast::Expr) -> Option<&str> {
    let ast::Expr::Member(m) = e else { return None };
    let ast::Expr::Ident(o) = &*m.obj else { return None };
    match (&*o.sym, &m.prop) {
        ("Math", ast::MemberProp::Ident(p)) => Some(&p.sym),
        _ => None,
    }
}

fn f64_text(v: f64) -> String {
    if v.is_infinite() {
        if v > 0.0 { "inf".into() } else { "-inf".into() }
    } else if v.is_nan() {
        "nan".into()
    } else {
        format!("{v:?}")
    }
}

fn escape(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("\\{b:02x}")).collect()
}

fn render(export: &str, name: &str, params: &[(String, Ty)], func: &Func) -> String {
    let mut out = format!("(func ${name} {export}");
    for (p, ty) in params {
        let _ = write!(out, " (param {p} {})", ty.wasm());
    }
    if func.ret != Ty::Void {
        let _ = write!(out, " (result {})", func.ret.wasm());
    }
    out.push('\n');
    for (l, ty) in &func.locals {
        let _ = writeln!(out, "(local {l} {})", ty.wasm());
    }
    out.push_str(&func.code);
    out.push_str(")\n");
    out
}

#[cfg(test)]
mod tests {
    use super::compile;

    fn ok(src: &str) {
        if let Err(e) = compile("t.ts", src) {
            panic!("{e}");
        }
    }

    fn fails(src: &str, msg: &str) {
        match compile("t.ts", src) {
            Ok(_) => panic!("compiled: {src}"),
            Err(e) => assert!(e.contains(msg), "{e}"),
        }
    }

    #[test]
    fn numbers_booleans_and_control_flow() {
        ok("function f(a: number, b: boolean): number { if (b && a > 1) return a % 3; return -a; }");
        ok("let s = 0; for (let i = 0; i < 10; i++) { if (i === 3) continue; if (i > 7) break; s += i; } console.log('s', s, s > 1);");
        ok("let n = 3; do { n--; } while (n > 0); while (true) { break; }");
        ok("function g(): void { return; } g(); let x: number; x = Math.max(1, Math.floor(2.5)); const y = x ? 1 : 2;");
        ok("console.log(h(1)); function h(x: number): number { return x; }");
    }

    #[test]
    fn unsupported_code_is_an_error_with_its_place() {
        fails("function f(x: any): number { return 1; }", "t.ts:1:15");
        fails("function f(x) { return 1; }", "needs a `number` or `boolean` type");
        fails("function f(x: number) { return 1; }", "needs a return type");
        fails("let a = 1; let b = true; a = b;", "expected number, found boolean");
        fails("const o = { a: 1 };", "not supported yet");
        fails("let s = 'x';", "not supported yet");
        fails("missing();", "`missing` is not a function");
    }
}
