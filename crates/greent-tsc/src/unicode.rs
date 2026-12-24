//! `\p{…}` of regular expressions. A program gets the tables of the
//! properties that it names in its literals and strings.

use std::collections::BTreeSet;

use icu_properties::props::{GeneralCategory, GeneralCategoryGroup, Script};
use icu_properties::script::ScriptWithExtensions;
use icu_properties::{CodePointMapData, CodePointSetData, PropertyParser};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

/// What is between the braces of every `\p{…}` and `\P{…}`.
#[derive(Default)]
pub(super) struct Properties(BTreeSet<String>);

impl Properties {
    fn text(&mut self, text: &str) {
        for part in text.split("\\p{").skip(1).chain(text.split("\\P{").skip(1)) {
            let end = part.find(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '=').unwrap_or(part.len());
            if part[end..].starts_with('}') {
                self.0.insert(part[..end].to_string());
            }
        }
    }

    /// The function that gives the library the tables: for each range, how
    /// far it starts from the end of the one before, and its length.
    pub(super) fn table(&self) -> String {
        let mut out = String::from("function __propertyTable(name: string): string {\n");
        for name in &self.0 {
            let mut text = String::new();
            let mut at = 0;
            match ranges(name) {
                Some(ranges) => {
                    for (from, to) in ranges {
                        text.push_str(&format!("{},{},", digits(from - at), digits(to - from)));
                        at = to;
                    }
                }
                None => text.push('?'),
            }
            out.push_str(&format!("  if (name === \"{name}\") return \"{text}\";\n"));
        }
        out + "  return \"\";\n}\n"
    }
}

impl Visit for Properties {
    fn visit_regex(&mut self, r: &ast::Regex) {
        self.text(&r.exp);
    }
    fn visit_str(&mut self, s: &ast::Str) {
        self.text(&s.value.to_string_lossy());
    }
    fn visit_tpl(&mut self, t: &ast::Tpl) {
        for q in &t.quasis {
            // As it is for `String.raw`, and with `\\` for one backslash.
            self.text(&q.raw);
            self.text(&q.raw.replace("\\\\", "\\"));
        }
        t.visit_children_with(self);
    }
}

/// In base 36.
fn digits(mut n: u32) -> String {
    let mut out = Vec::new();
    loop {
        out.push(char::from_digit(n % 36, 36).expect("a digit"));
        n /= 36;
        if n == 0 {
            return out.iter().rev().collect();
        }
    }
}

fn ranges(name: &str) -> Option<Vec<(u32, u32)>> {
    let category = |name: &str| {
        let group = PropertyParser::<GeneralCategoryGroup>::new().get_strict(name)?;
        Some(CodePointMapData::<GeneralCategory>::new().iter_ranges_for_group(group).map(|r| (*r.start(), *r.end())).collect())
    };
    let script = |name: &str| PropertyParser::<Script>::new().get_strict(name);
    match name.split_once('=') {
        Some(("General_Category" | "gc", v)) => category(v),
        Some(("Script" | "sc", v)) => Some(CodePointMapData::<Script>::new().iter_ranges_for_value(script(v)?).map(|r| (*r.start(), *r.end())).collect()),
        Some(("Script_Extensions" | "scx", v)) => Some(ScriptWithExtensions::new().get_script_extensions_ranges(script(v)?).map(|r| (*r.start(), *r.end())).collect()),
        Some(_) => None,
        None => match name {
            "space" => ranges("White_Space"),
            "Any" => Some(vec![(0, 0x10FFFF)]),
            "ASCII" => Some(vec![(0, 0x7F)]),
            "Assigned" => {
                let cn = PropertyParser::<GeneralCategoryGroup>::new().get_strict("Cn")?;
                Some(CodePointMapData::<GeneralCategory>::new().iter_ranges_for_group(cn.complement()).map(|r| (*r.start(), *r.end())).collect())
            }
            _ => category(name).or_else(|| Some(CodePointSetData::new_for_ecma262(name.as_bytes())?.iter_ranges().map(|r| (*r.start(), *r.end())).collect())),
        },
    }
}
