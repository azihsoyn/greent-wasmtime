//! `\p{…}` of regular expressions. A program gets the tables of the
//! properties that it names in its literals and strings.

use std::collections::BTreeSet;

use icu_properties::props::{ExtendedPictographic, GeneralCategory, GeneralCategoryGroup, GraphemeClusterBreak, IndicConjunctBreak, Script};
use icu_properties::script::ScriptWithExtensions;
use icu_properties::{CodePointMapData, CodePointSetData, PropertyParser};
use swc_ecma_ast as ast;
use swc_ecma_visit::{Visit, VisitWith};

/// What is between the braces of every `\p{…}` and `\P{…}`.
#[derive(Default)]
pub(super) struct Properties(BTreeSet<String>, bool);

/// The properties of strings, which only the flag `v` has: a name and a
/// pattern on each line, made from what Node 26 (Unicode 17) matches.
const OF_STRINGS: &str = include_str!("emoji.txt");

/// The pattern for a property of strings.
fn of_strings(name: &str) -> Option<String> {
    let one = |name: &str| OF_STRINGS.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(' '));
    if name != "RGI_Emoji" {
        return one(name).map(|p| format!("(?:{p})"));
    }
    // The longest ones first.
    let kinds = ["RGI_Emoji_ZWJ_Sequence", "RGI_Emoji_Tag_Sequence", "Emoji_Keycap_Sequence", "RGI_Emoji_Modifier_Sequence", "RGI_Emoji_Flag_Sequence", "Basic_Emoji"];
    Some(format!("(?:{})", kinds.iter().filter_map(|k| one(k)).collect::<Vec<_>>().join("|")))
}

/// How the characters of `Intl.Segmenter` take part in clusters: the end of
/// each range and its class, which `intl.ts` lists. Hangul syllables are not
/// in it.
pub(super) fn clusters() -> String {
    let breaks = CodePointMapData::<GraphemeClusterBreak>::new();
    let conjuncts = CodePointMapData::<IndicConjunctBreak>::new();
    let pictures = CodePointSetData::new::<ExtendedPictographic>();
    let class = |c: u32| {
        use GraphemeClusterBreak as G;
        match breaks.get32(c) {
            G::CR => 1,
            G::LF => 2,
            G::Control => 3,
            G::Extend => match conjuncts.get32(c) {
                IndicConjunctBreak::Linker => 15,
                IndicConjunctBreak::Extend => 4,
                _ => 16,
            },
            G::ZWJ => 5,
            G::RegionalIndicator => 6,
            G::Prepend => 7,
            G::SpacingMark => 8,
            G::L => 9,
            G::V => 10,
            G::T => 11,
            _ if (0xAC00..=0xD7A3).contains(&c) => 0,
            _ if conjuncts.get32(c) == IndicConjunctBreak::Consonant => 14,
            _ if pictures.contains32(c) => 13,
            _ => 0,
        }
    };
    let (mut out, mut from, mut last) = (String::new(), 0, class(0));
    for c in 1..=0x110000 {
        let now = if c == 0x110000 { 99 } else { class(c) };
        if now != last {
            out.push_str(&format!("{},{},", digits(c - from), digits(last)));
            (from, last) = (c, now);
        }
    }
    format!("function __clusterTable(): string {{ return \"{out}\"; }}\n")
}

impl Properties {
    /// Whether a regular expression can have the flag `v`.
    pub(super) fn sets(&self) -> bool {
        self.1
    }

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
            if let Some(p) = of_strings(name) {
                out.push_str(&format!("  if (name === \"{name}\") return {p:?};\n"));
                continue;
            }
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
        self.1 |= r.flags.contains('v');
        self.text(&r.exp);
    }
    fn visit_str(&mut self, s: &ast::Str) {
        let text = s.value.to_string_lossy();
        self.1 |= text.contains('v') && text.chars().all(|c| "dgimsuvy".contains(c));
        self.text(&text);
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
