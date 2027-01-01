//! `import.meta.url` and the other members of `import.meta`. They are what
//! they are where the program is compiled, as `__filename` is.
//! `import.meta.env`, which other systems have, is `undefined`.

use std::path::PathBuf;

use swc_ecma_ast as ast;
use swc_ecma_visit::{VisitMut, VisitMutWith};

pub(super) struct Members {
    pub(super) path: PathBuf,
    pub(super) entry: bool,
}

/// Puts the path of the program into `node/process.ts`, or none.
pub(super) struct Main(pub(super) String);

impl VisitMut for Main {
    fn visit_mut_str(&mut self, s: &mut ast::Str) {
        if s.value == *"%main%" {
            s.value = self.0.as_str().into();
            s.raw = None;
        }
    }
}

/// The path as `pathToFileURL` writes it.
pub(super) fn url(path: &str) -> String {
    let mut out = String::from("file://");
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.!~*'();:@&=+$,[]|^".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

impl VisitMut for Members {
    fn visit_mut_expr(&mut self, e: &mut ast::Expr) {
        e.visit_mut_children_with(self);
        let ast::Expr::Member(m) = &*e else { return };
        let ast::MemberProp::Ident(p) = &m.prop else { return };
        if !matches!(super::strip(&m.obj), ast::Expr::MetaProp(t) if t.kind == ast::MetaPropKind::ImportMeta) {
            return;
        }
        let text = |s: &str| super::records::text(s, m.span);
        *e = match &*p.sym {
            "url" => text(&url(&self.path.to_string_lossy())),
            "filename" => text(&self.path.to_string_lossy()),
            "dirname" => text(&self.path.parent().unwrap_or(&self.path).to_string_lossy()),
            "main" => ast::Expr::Lit(ast::Lit::Bool(ast::Bool { span: m.span, value: self.entry })),
            "resolve" => return,
            _ => super::records::ident("undefined", m.span),
        };
    }
}
