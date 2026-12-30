//! `String.alphabet = "abc"`: what a JavaScript program adds to a class of the
//! language is kept as `globalThis.__String_alphabet`. A name that nobody adds
//! is `undefined`, as in Node.

use std::collections::HashSet;

use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitMut, VisitMutWith, VisitWith};

use super::strip;

/// Everything that Node has there, also what is not supported.
const HAS: [(&str, &str); 14] = [
    ("String", "fromCharCode fromCodePoint raw"),
    ("Number", "isFinite isInteger isNaN isSafeInteger parseFloat parseInt MAX_VALUE MIN_VALUE NaN NEGATIVE_INFINITY POSITIVE_INFINITY MAX_SAFE_INTEGER MIN_SAFE_INTEGER EPSILON"),
    ("Boolean", ""),
    ("Array", "isArray from fromAsync of"),
    ("Object", "assign getOwnPropertyDescriptor getOwnPropertyDescriptors getOwnPropertyNames getOwnPropertySymbols hasOwn is preventExtensions seal create defineProperties defineProperty freeze getPrototypeOf setPrototypeOf \
        isExtensible isFrozen isSealed keys entries fromEntries values groupBy"),
    ("Date", "now parse UTC"),
    ("Promise", "all allSettled any race resolve reject withResolvers try"),
    ("RegExp", "input lastMatch lastParen leftContext rightContext escape"),
    ("Function", ""),
    ("Map", "groupBy"),
    ("Set", ""),
    ("Math", "abs acos acosh asin asinh atan atanh atan2 ceil cbrt expm1 clz32 cos cosh exp floor fround hypot imul log log1p log2 log10 max min pow random round sign sin sinh sqrt tan tanh trunc E LN10 LN2 LOG10E \
        LOG2E PI SQRT1_2 SQRT2 f16round sumPrecise"),
    ("JSON", "parse stringify rawJSON isRawJSON"),
    ("Reflect", "defineProperty deleteProperty apply construct get getOwnPropertyDescriptor getPrototypeOf has isExtensible ownKeys preventExtensions set setPrototypeOf"),
];
/// What every function and object has.
const OF_ALL: &str = "length name prototype apply bind call toString constructor hasOwnProperty isPrototypeOf propertyIsEnumerable valueOf toLocaleString arguments caller __proto__ \
    __defineGetter__ __defineSetter__ __lookupGetter__ __lookupSetter__";

#[derive(Default)]
struct Names(HashSet<String>);

impl Visit for Names {
    fn visit_binding_ident(&mut self, i: &ast::BindingIdent) {
        self.0.insert(i.id.sym.to_string());
    }
    fn visit_fn_decl(&mut self, f: &ast::FnDecl) {
        self.0.insert(f.ident.sym.to_string());
        f.visit_children_with(self);
    }
    fn visit_class_decl(&mut self, c: &ast::ClassDecl) {
        self.0.insert(c.ident.sym.to_string());
        c.visit_children_with(self);
    }
    fn visit_import_decl(&mut self, i: &ast::ImportDecl) {
        self.0.extend(i.specifiers.iter().map(|s| s.local().sym.to_string()));
    }
}

struct Statics(HashSet<String>);

impl VisitMut for Statics {
    fn visit_mut_member_expr(&mut self, m: &mut ast::MemberExpr) {
        m.visit_mut_children_with(self);
        let (ast::Expr::Ident(of), ast::MemberProp::Ident(p)) = (strip(&m.obj), &mut m.prop) else { return };
        let Some((_, has)) = HAS.iter().find(|(c, _)| *c == &*of.sym) else { return };
        let among = |l: &str| l.split_whitespace().any(|n| n == &*p.sym);
        if among(has) || among(OF_ALL) || p.sym.starts_with(['_', '%', '@']) || self.0.contains(&*of.sym) {
            return;
        }
        p.sym = format!("__{}_{}", of.sym, p.sym).into();
        *m.obj = super::records::ident("globalThis", m.span);
    }
}

pub(super) fn rewrite(m: &mut ast::Module) {
    let mut names = Names::default();
    m.visit_with(&mut names);
    if !names.0.contains("globalThis") {
        m.visit_mut_with(&mut Statics(names.0));
    }
}
