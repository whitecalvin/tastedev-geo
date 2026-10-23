//! A bounded, data-only subset of SLD label expressions; never executes code or reads URLs.
use quick_xml::{Reader, events::Event};

use crate::{StyleError, StyleParameter, local_name};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelFunction {
    Concat,
    IfThenElse,
    Equal,
    Less,
    Recode,
    Language,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LabelExpression {
    Literal(String),
    Property(String),
    Function(LabelFunction, Vec<Self>),
}

enum Kind {
    Label,
    Literal,
    Property,
    Function(LabelFunction),
}
struct Frame {
    kind: Kind,
    text: String,
    args: Vec<LabelExpression>,
}

fn invalid() -> StyleError {
    StyleError::Unsupported {
        element: "label expression".into(),
        position: 0,
    }
}

fn finish(mut frame: Frame) -> Result<LabelExpression, StyleError> {
    Ok(match frame.kind {
        Kind::Label => {
            if frame.args.is_empty() {
                LabelExpression::Literal(frame.text)
            } else {
                if !frame.text.trim().is_empty() {
                    frame.args.push(LabelExpression::Literal(frame.text));
                }
                if frame.args.len() == 1 {
                    frame.args.remove(0)
                } else {
                    LabelExpression::Function(LabelFunction::Concat, frame.args)
                }
            }
        }
        Kind::Literal if frame.args.is_empty() => LabelExpression::Literal(frame.text),
        Kind::Property
            if frame.args.is_empty() && !frame.text.is_empty() && frame.text.len() <= 256 =>
        {
            LabelExpression::Property(frame.text.trim().into())
        }
        Kind::Function(function) if frame.text.trim().is_empty() => {
            let count = frame.args.len();
            let valid = match function {
                LabelFunction::Concat => (1..=32).contains(&count),
                LabelFunction::IfThenElse => count == 3,
                LabelFunction::Equal | LabelFunction::Less => count == 2,
                LabelFunction::Recode => (3..=255).contains(&count) && !count.is_multiple_of(2),
                LabelFunction::Language => count == 0,
            };
            if !valid {
                return Err(invalid());
            }
            LabelExpression::Function(function, frame.args)
        }
        _ => return Err(invalid()),
    })
}

fn element_kind(event: &quick_xml::events::BytesStart<'_>) -> Result<Kind, StyleError> {
    Ok(match local_name(event.name().as_ref()).as_str() {
        "Label" => Kind::Label,
        "Literal" => Kind::Literal,
        "PropertyName" => Kind::Property,
        "Function" => {
            let name = event
                .attributes()
                .flatten()
                .find_map(|attribute| {
                    (local_name(attribute.key.as_ref()) == "name").then(|| {
                        String::from_utf8_lossy(attribute.value.as_ref()).to_ascii_lowercase()
                    })
                })
                .ok_or_else(invalid)?;
            Kind::Function(match name.as_str() {
                "strconcat" | "concat" => LabelFunction::Concat,
                "if_then_else" => LabelFunction::IfThenElse,
                "equalto" => LabelFunction::Equal,
                "lessthan" => LabelFunction::Less,
                "recode" => LabelFunction::Recode,
                "language" => LabelFunction::Language,
                _ => return Err(invalid()),
            })
        }
        _ => return Err(invalid()),
    })
}
pub(crate) fn parse(input: &[u8]) -> Result<StyleParameter, StyleError> {
    let mut reader = Reader::from_reader(input);
    reader.config_mut().trim_text(false);
    reader.config_mut().expand_empty_elements = true;
    let mut stack = Vec::<Frame>::new();
    let mut result = None;
    let mut nodes = 0usize;
    loop {
        match reader.read_event().map_err(|_| invalid())? {
            Event::Start(event) => {
                nodes += 1;
                if nodes > 256 || stack.len() >= 16 {
                    return Err(StyleError::StructuralLimit);
                }
                let kind = element_kind(&event)?;
                if matches!(kind, Kind::Label) && !stack.is_empty() {
                    return Err(invalid());
                }
                if let Some(parent) = stack.last_mut()
                    && matches!(parent.kind, Kind::Label)
                {
                    if parent.text.trim().is_empty() {
                        parent.text.clear();
                    } else {
                        parent
                            .args
                            .push(LabelExpression::Literal(std::mem::take(&mut parent.text)));
                    }
                }
                stack.push(Frame {
                    kind,
                    text: String::new(),
                    args: Vec::new(),
                });
            }
            Event::Text(text) => {
                let frame = stack.last_mut().ok_or_else(invalid)?;
                frame.text.push_str(&text.decode().map_err(|_| invalid())?);
                if frame.text.len() > 8192 {
                    return Err(StyleError::StructuralLimit);
                }
            }
            Event::GeneralRef(reference) => {
                let reference = reference.decode().map_err(|_| invalid())?;
                let encoded = format!("&{reference};");
                let decoded =
                    quick_xml::escape::unescape(&encoded).map_err(|_| StyleError::ForbiddenXml)?;
                let frame = stack.last_mut().ok_or_else(invalid)?;
                frame.text.push_str(&decoded);
                if frame.text.len() > 8192 {
                    return Err(StyleError::StructuralLimit);
                }
            }
            Event::End(_) => {
                let expression = finish(stack.pop().ok_or_else(invalid)?)?;
                if let Some(parent) = stack.last_mut() {
                    parent.args.push(expression);
                } else if result.replace(expression).is_some() {
                    return Err(invalid());
                }
            }
            Event::Comment(_) => {}
            Event::Eof => break,
            _ => return Err(invalid()),
        }
    }
    if !stack.is_empty() {
        return Err(invalid());
    }
    Ok(match result.ok_or_else(invalid)? {
        LabelExpression::Literal(value) => StyleParameter::Label(value),
        LabelExpression::Property(value) => StyleParameter::LabelProperty(value),
        LabelExpression::Function(LabelFunction::Concat, args)
            if args
                .iter()
                .all(|arg| matches!(arg, LabelExpression::Literal(_))) =>
        {
            StyleParameter::Label(
                args.into_iter()
                    .map(|arg| match arg {
                        LabelExpression::Literal(value) => value,
                        _ => unreachable!(),
                    })
                    .collect(),
            )
        }
        expression @ LabelExpression::Function(..) => StyleParameter::LabelExpression(expression),
    })
}
