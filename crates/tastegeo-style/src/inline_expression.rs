//! Bounded inline string expressions used by SLD mark names.
use crate::{LabelExpression, LabelFunction};

pub(super) fn parse(value: &str) -> Option<LabelExpression> {
    let input = value.strip_prefix("${")?.strip_suffix('}')?;
    if input.len() > 8192 {
        return None;
    }
    let mut parser = Parser {
        input,
        offset: 0,
        nodes: 0,
    };
    let expression = parser.expression(0)?;
    parser.whitespace();
    (parser.offset == input.len()).then_some(expression)
}

struct Parser<'a> {
    input: &'a str,
    offset: usize,
    nodes: usize,
}

impl Parser<'_> {
    fn whitespace(&mut self) {
        while self
            .input
            .as_bytes()
            .get(self.offset)
            .is_some_and(u8::is_ascii_whitespace)
        {
            self.offset += 1;
        }
    }

    fn take(&mut self, byte: u8) -> bool {
        self.whitespace();
        if self.input.as_bytes().get(self.offset) == Some(&byte) {
            self.offset += 1;
            true
        } else {
            false
        }
    }

    fn expression(&mut self, depth: usize) -> Option<LabelExpression> {
        self.nodes += 1;
        if depth >= 16 || self.nodes > 256 {
            return None;
        }
        self.whitespace();
        if self.take(b'\'') {
            let mut value = String::new();
            loop {
                let start = self.offset;
                self.offset += self.input.get(start..)?.find('\'')?;
                value.push_str(&self.input[start..self.offset]);
                self.offset += 1;
                if self.input.as_bytes().get(self.offset) != Some(&b'\'') {
                    return Some(LabelExpression::Literal(value));
                }
                value.push('\'');
                self.offset += 1;
            }
        }
        let rest = self.input.get(self.offset..)?;
        let length = rest
            .find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '.')))
            .unwrap_or(rest.len());
        let name = &rest[..length];
        self.offset += length;
        if name.is_empty() || name.len() > 256 {
            return None;
        }
        if !self.take(b'(') {
            if matches!(name, "true" | "false") || name.parse::<f64>().is_ok() {
                return Some(LabelExpression::Literal(name.into()));
            }
            return Some(LabelExpression::Property(name.into()));
        }
        let (function, count) = match name.to_ascii_lowercase().as_str() {
            "if_then_else" => (LabelFunction::IfThenElse, 3),
            "equalto" => (LabelFunction::Equal, 2),
            _ => return None,
        };
        let mut args = Vec::with_capacity(count);
        for index in 0..count {
            if index > 0 && !self.take(b',') {
                return None;
            }
            args.push(self.expression(depth + 1)?);
        }
        self.take(b')')
            .then_some(LabelExpression::Function(function, args))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_conditional_mark_and_escaped_literal() {
        assert!(matches!(
            parse("${if_then_else(equalTo(featurecla,'Admin-0 capital'),'star','circle')}"),
            Some(LabelExpression::Function(LabelFunction::IfThenElse, _))
        ));
        assert_eq!(
            parse("${'a''b'}"),
            Some(LabelExpression::Literal("a'b".into()))
        );
    }

    #[test]
    fn reads_names_of_any_script() {
        assert_eq!(
            parse("${도로명}"),
            Some(LabelExpression::Property("도로명".into()))
        );
    }

    #[test]
    fn rejects_incomplete_unknown_and_unbounded_expressions() {
        for value in [
            "${env('key')}",
            "${equalTo(a,'x','y')}",
            "${equalTo(a,'x') trailing}",
            "${'unfinished}",
        ] {
            assert_eq!(parse(value), None);
        }
        let deep = format!("${{{}a{}}}", "equalTo(a,".repeat(20), ")".repeat(20));
        assert_eq!(parse(&deep), None);
        assert_eq!(parse(&format!("${{'{}'}}", "a".repeat(8193))), None);
    }
}
