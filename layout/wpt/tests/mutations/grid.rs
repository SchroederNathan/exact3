//! Grid checks written as a table of literal calls. Bind arguments directly to
//! CSS and expectation values so no argument can introduce a script statement.

use super::{
    is_ident, parse_string_lit, skip_comments, ElementRef, ParsedScript, ScriptAction, MAX_ACTIONS,
};
use crate::css::Selectors;
use std::collections::BTreeMap;

struct Input<'a>(&'a str);

impl<'a> Input<'a> {
    fn eat(&mut self, token: &str) -> bool {
        let Ok(rest) = skip_comments(self.0) else {
            return false;
        };
        let Some(tail) = rest.strip_prefix(token) else {
            return false;
        };
        self.0 = tail;
        true
    }

    fn expect(&mut self, token: &str) -> Option<()> {
        self.eat(token).then_some(())
    }

    fn word(&mut self) -> Option<&'a str> {
        let rest = skip_comments(self.0).ok()?;
        let end = rest
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '$')
            .unwrap_or(rest.len());
        self.0 = &rest[end..];
        is_ident(&rest[..end]).then_some(&rest[..end])
    }

    fn name(&mut self) -> Option<&'a str> {
        // Keep the document, checker and completion callbacks unshadowed.
        const RESERVED: &str = "arguments await break case catch class const continue debugger \
            default delete do else enum eval export extends false finally for function if import \
            in instanceof let new null return super switch this throw true try typeof var void \
            while with yield document window checkLayout done setup __proto__";
        let name = self.word()?;
        (!RESERVED.split_ascii_whitespace().any(|word| word == name)).then_some(name)
    }

    fn literal(&mut self) -> Option<&'a str> {
        let (text, tail) = parse_string_lit(skip_comments(self.0).ok()?)?;
        self.0 = tail;
        Some(text)
    }

    fn argument(&mut self) -> Option<Argument<'a>> {
        if !self.eat("{") {
            return Some(Argument::Text(self.literal()?));
        }
        let mut fields = BTreeMap::new();
        loop {
            let key = self.literal().or_else(|| self.word())?;
            self.expect(":")?;
            if key == "__proto__" || fields.insert(key, self.literal()?).is_some() {
                return None;
            }
            if self.eat("}") {
                return Some(Argument::Record(fields));
            }
            self.expect(",")?;
        }
    }

    fn target(&mut self) -> Option<ElementRef> {
        if self.eat("document.getElementById(") {
            let id = self.literal().filter(|id| !id.is_empty())?;
            self.expect(")")?;
            return Some(ElementRef::Id(id.into()));
        }
        self.expect("document.getElementsByClassName(")?;
        let class = self.literal()?;
        if class.is_empty() || class.contains(crate::css::space) {
            return None;
        }
        self.expect(")[0]")?;
        Some(ElementRef::FirstClass(class.into()))
    }
}

enum Argument<'a> {
    Text(&'a str),
    Record(BTreeMap<&'a str, &'a str>),
}

enum Write<'a> {
    Track(ElementRef, String, usize),
    Expect(ElementRef, &'a str, usize, &'a str),
}

struct Helper<'a> {
    arity: usize,
    writes: Vec<Write<'a>>,
    selector: &'a str,
}

impl<'a> Input<'a> {
    fn helper(&mut self) -> Option<Helper<'a>> {
        let mut params = BTreeMap::new();
        loop {
            if params.insert(self.name()?, params.len()).is_some() {
                return None;
            }
            if self.eat(")") {
                break;
            }
            self.expect(",")?;
        }
        self.expect("{")?;
        let mut targets = BTreeMap::new();
        let mut writes = Vec::new();
        loop {
            let lhs = self.word()?;
            if lhs == "checkLayout" {
                self.expect("(")?;
                let selector = self.literal()?;
                if selector.contains('[') || !writes.iter().any(|w| matches!(w, Write::Track(..))) {
                    return None;
                }
                self.expect(",")?;
                self.expect("false")?;
                self.expect(")")?;
                self.expect(";")?;
                self.expect("}")?;
                return Some(Helper {
                    arity: params.len(),
                    writes,
                    selector,
                });
            }
            if matches!(lhs, "let" | "const" | "var") {
                let name = self.name()?;
                self.expect("=")?;
                if params.contains_key(name) || targets.insert(name, self.target()?).is_some() {
                    return None;
                }
            } else {
                if writes.len() == MAX_ACTIONS {
                    return None;
                }
                let target = targets.get(lhs)?.clone();
                if self.eat(".style.") {
                    let prop = self.word()?;
                    if !matches!(
                        prop,
                        "gridTemplateRows" | "gridTemplateColumns" | "gridTemplateAreas"
                    ) {
                        return None;
                    }
                    self.expect("=")?;
                    writes.push(Write::Track(
                        target,
                        super::camel_to_kebab(prop)?,
                        *params.get(self.word()?)?,
                    ));
                } else {
                    self.expect(".setAttribute(")?;
                    let attr = self.literal()?;
                    if !matches!(
                        attr,
                        "data-expected-width"
                            | "data-expected-height"
                            | "data-offset-x"
                            | "data-offset-y"
                    ) {
                        return None;
                    }
                    self.expect(",")?;
                    let index = *params.get(self.word()?)?;
                    self.expect(".")?;
                    writes.push(Write::Expect(target, attr, index, self.word()?));
                    self.expect(")")?;
                }
            }
            self.expect(";")?;
        }
    }
}

pub(super) fn parse(source: &str, entry: &str) -> Option<ParsedScript> {
    let mut input = Input(source);
    (input.word()? == "function").then_some(())?;
    let helper_name = input.name()?;
    input.expect("(")?;
    let helper = input.helper()?;
    (input.word()? == "function").then_some(())?;
    if input.name()? != entry || helper_name == entry {
        return None;
    }
    input.expect("()")?;
    input.expect("{")?;
    let mut actions = Vec::new();
    loop {
        let name = input.word()?;
        if name == "done" {
            input.expect("()")?;
            input.expect(";")?;
            input.expect("}")?;
            break;
        }
        if name != helper_name || actions.len() + helper.writes.len() + 1 > MAX_ACTIONS {
            return None;
        }
        input.expect("(")?;
        let mut args = Vec::new();
        for index in 0..helper.arity {
            if index > 0 {
                input.expect(",")?;
            }
            args.push(input.argument()?);
        }
        input.expect(")")?;
        input.expect(";")?;
        for write in &helper.writes {
            actions.push(match write {
                Write::Track(target, prop, i) => {
                    let Argument::Text(value) = args[*i] else {
                        return None;
                    };
                    ScriptAction::SetStyle {
                        target: target.clone(),
                        prop: prop.clone(),
                        value: value.into(),
                    }
                }
                Write::Expect(target, attr, i, key) => {
                    let Argument::Record(fields) = &args[*i] else {
                        return None;
                    };
                    ScriptAction::SetDataAttr {
                        target: target.clone(),
                        attr: (*attr).into(),
                        value: (*fields.get(key)?).into(),
                    }
                }
            });
        }
        actions.push(ScriptAction::Check {
            selectors: Selectors::parse(helper.selector).ok()?,
            done: false,
        });
    }
    skip_comments(input.0)
        .ok()?
        .is_empty()
        .then_some(ParsedScript {
            actions,
            has_done_call: true,
        })
}
