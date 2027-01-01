//! `namespace N { ... }`: its declarations go to the top level under names of
//! their own, such as `N%x`. For the rest of the program `N` is what an
//! `import * as N` gives, of a file that exports these (`modules.rs`).

use std::collections::{BTreeMap, HashSet};

use swc_common::{Span, Spanned};
use swc_ecma_ast as ast;
use swc_ecma_visit::VisitMutWith;

use super::modules::declared;
use super::nested::Global;

/// One namespace of a file.
pub(super) struct Space {
    /// `N`, or `N%M` for one in another.
    pub(super) name: String,
    pub(super) span: Span,
    /// Whether the file exports it.
    pub(super) exported: bool,
    /// What it exports, and the names that this has in the file. That can be
    /// the name of another namespace.
    pub(super) members: BTreeMap<String, String>,
    /// How many blocks it has.
    blocks: usize,
}

type R<T> = Result<T, (Span, String)>;

#[derive(Default)]
struct Spaces {
    all: Vec<Space>,
    /// New names, with those that the source has.
    names: Vec<(String, String)>,
}

impl Spaces {
    fn space(&mut self, name: &str, span: Span, exported: bool) -> usize {
        let at = self.all.iter().position(|s| s.name == name).unwrap_or_else(|| {
            self.all.push(Space { name: name.into(), span, exported, members: BTreeMap::new(), blocks: 0 });
            self.all.len() - 1
        });
        self.all[at].exported |= exported;
        at
    }

    /// The statements of a block of namespace `at`.
    fn block(&mut self, at: usize, body: ast::TsNamespaceBody) -> R<Vec<ast::Stmt>> {
        let path = self.all[at].name.clone();
        let nth = self.all[at].blocks;
        self.all[at].blocks += 1;
        let items = match body {
            ast::TsNamespaceBody::TsModuleBlock(b) => b.body,
            // `namespace A.B { ... }`
            ast::TsNamespaceBody::TsNamespaceDecl(n) => {
                let (name, full) = (n.id.sym.to_string(), format!("{path}%{}", n.id.sym));
                let inner = self.space(&full, n.span, false);
                self.all[at].members.insert(name, full);
                return self.block(inner, *n.body);
            }
        };
        let mut out = Vec::new();
        let mut own: BTreeMap<String, String> = BTreeMap::new();
        for item in items {
            let (d, exported) = match item {
                ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => (d, false),
                ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => (e.decl, true),
                ast::ModuleItem::Stmt(s) => {
                    out.push(s);
                    continue;
                }
                d => return Err((d.span(), "this kind of import or export is not supported in a namespace yet".into())),
            };
            let mut names = HashSet::new();
            let d = match d {
                ast::Decl::TsModule(t) => {
                    let ast::TsModuleName::Ident(i) = &t.id else { return Err((t.span, "this is not supported in a namespace".into())) };
                    let Some(body) = t.body.filter(|_| !t.declare) else { continue };
                    names.insert(i.sym.to_string());
                    let inner = self.space(&format!("{path}%{}", i.sym), t.span, false);
                    out.extend(self.block(inner, body)?);
                    None
                }
                d => {
                    declared(&d, &mut names);
                    Some(d)
                }
            };
            for n in names {
                // Only what is exported is there for the other blocks.
                let new = if exported || nth == 0 || d.is_none() { format!("{path}%{n}") } else { format!("{path}%{nth}%{n}") };
                if exported {
                    self.all[at].members.insert(n.clone(), new.clone());
                }
                own.insert(n, new);
            }
            out.extend(d.map(ast::Stmt::Decl));
        }
        for (n, new) in &self.all[at].members {
            own.entry(n.clone()).or_insert_with(|| new.clone());
        }
        for (n, new) in own {
            out.visit_mut_with(&mut Global::one(&n, &new));
            self.names.push((new, n));
        }
        Ok(out)
    }
}

/// Whether `declare namespace N { ... }` has only types.
fn only_types(t: &ast::TsModuleDecl) -> bool {
    let Some(ast::TsNamespaceBody::TsModuleBlock(b)) = &t.body else { return false };
    b.body.iter().all(|i| {
        let d = match i {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) => d,
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => &e.decl,
            _ => return false,
        };
        matches!(d, ast::Decl::TsInterface(_) | ast::Decl::TsTypeAlias(_))
    })
}

/// Takes the namespaces out of `m`. Also gives the new names with the old ones.
pub(super) fn flatten(m: &mut ast::Module) -> R<(Vec<Space>, Vec<(String, String)>)> {
    let named = |t: &ast::TsModuleDecl| (!t.declare || only_types(t)) && !t.global && t.body.is_some() && matches!(t.id, ast::TsModuleName::Ident(_));
    let decl = |i: &ast::ModuleItem| match i {
        ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::TsModule(t))) => named(t),
        ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(e)) => matches!(&e.decl, ast::Decl::TsModule(t) if named(t)),
        _ => false,
    };
    let mut spaces = Spaces::default();
    if !m.body.iter().any(decl) {
        return Ok((spaces.all, spaces.names));
    }
    for item in std::mem::take(&mut m.body) {
        if !decl(&item) {
            m.body.push(item);
            continue;
        }
        let (t, exported) = match item {
            ast::ModuleItem::Stmt(ast::Stmt::Decl(ast::Decl::TsModule(t))) => (t, false),
            ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { decl: ast::Decl::TsModule(t), .. })) => (t, true),
            _ => unreachable!(),
        };
        let (ast::TsModuleName::Ident(i), Some(mut body)) = (t.id, t.body) else { unreachable!() };
        // All of a declared one is exported.
        if let (true, ast::TsNamespaceBody::TsModuleBlock(b)) = (t.declare, &mut body) {
            for i in &mut b.body {
                if let ast::ModuleItem::Stmt(ast::Stmt::Decl(d)) = i {
                    *i = ast::ModuleItem::ModuleDecl(ast::ModuleDecl::ExportDecl(ast::ExportDecl { span: d.span(), decl: d.clone() }));
                }
            }
        }
        let at = spaces.space(&i.sym, i.span, exported);
        let stmts = spaces.block(at, body)?;
        m.body.extend(stmts.into_iter().map(ast::ModuleItem::Stmt));
    }
    Ok((spaces.all, spaces.names))
}
