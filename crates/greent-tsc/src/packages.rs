//! The parts of a `package.json` that say which file a package's name stands
//! for: `main` and `exports`.

use swc_common::{BytePos, input::StringInput};
use swc_ecma_ast as ast;
use swc_ecma_parser::{Parser, Syntax};

pub(super) struct Package {
    pub(super) main: Option<String>,
    /// The file for browsers.
    pub(super) browser: Option<String>,
    exports: Option<ast::Expr>,
    /// What names such as `#colors` stand for in the package.
    imports: Option<ast::Expr>,
}

fn text(e: &ast::Expr) -> Option<String> {
    match e {
        ast::Expr::Lit(ast::Lit::Str(s)) => Some(s.value.to_string_lossy().into_owned()),
        _ => None,
    }
}

/// The names and values of an object, in order.
fn members(e: &ast::Expr) -> Option<Vec<(String, &ast::Expr)>> {
    let ast::Expr::Object(o) = e else { return None };
    let mut found = Vec::new();
    for p in &o.props {
        if let ast::PropOrSpread::Prop(p) = p {
            if let ast::Prop::KeyValue(kv) = &**p {
                let name = match &kv.key {
                    ast::PropName::Str(s) => s.value.to_string_lossy().into_owned(),
                    ast::PropName::Ident(i) => i.sym.to_string(),
                    _ => continue,
                };
                found.push((name, &*kv.value));
            }
        }
    }
    Some(found)
}

/// The file for the first condition that holds.
fn chosen(e: &ast::Expr, commonjs: bool) -> Option<String> {
    if let ast::Expr::Array(a) = e {
        return a.elems.iter().flatten().find_map(|e| chosen(&e.expr, commonjs));
    }
    if let Some(t) = text(e) {
        return Some(t);
    }
    let holds = |c: &str| matches!(c, "node" | "default") || c == if commonjs { "require" } else { "import" };
    members(e)?.into_iter().filter(|(c, _)| holds(c)).find_map(|(_, e)| chosen(e, commonjs))
}

fn among(paths: &[(String, &ast::Expr)], wanted: &str, commonjs: bool) -> Option<String> {
    if let Some((_, e)) = paths.iter().find(|(n, _)| *n == wanted) {
        return chosen(e, commonjs);
    }
    // `"./lib/*": "./dist/*.js"`
    paths.iter().find_map(|(n, e)| {
        let (before, after) = n.split_once('*')?;
        let part = wanted.strip_prefix(before)?.strip_suffix(after)?;
        Some(chosen(e, commonjs)?.replace('*', part))
    })
}

impl Package {
    pub(super) fn read(json: &str) -> Option<Package> {
        let json = format!("({json})");
        let end = BytePos(1 + json.len() as u32);
        let e = Parser::new(Syntax::default(), StringInput::new(&json, BytePos(1), end), None).parse_expr().ok()?;
        let ast::Expr::Paren(p) = &*e else { return None };
        let all = members(&p.expr)?;
        let get = |name: &str| all.iter().find(|(n, _)| n == name).map(|(_, e)| *e);
        Some(Package { main: get("main").and_then(text), browser: get("browser").and_then(text), exports: get("exports").cloned(), imports: get("imports").cloned() })
    }

    /// What `imports` gives for `#name`: `./x.js`, or the name of a package.
    pub(super) fn inside(&self, name: &str, commonjs: bool) -> Option<String> {
        among(&members(self.imports.as_ref()?)?, name, commonjs)
    }

    /// The file that `exports` gives for `path` in the package.
    pub(super) fn exported(&self, path: &str, commonjs: bool) -> Option<String> {
        let all = self.exports.as_ref()?;
        let paths = members(all).filter(|m| m.iter().any(|(n, _)| n.starts_with('.')));
        let Some(paths) = paths else { return chosen(all, commonjs).filter(|_| path.is_empty()) };
        let wanted = if path.is_empty() { ".".to_string() } else { format!("./{path}") };
        among(&paths, &wanted, commonjs)
    }
}
