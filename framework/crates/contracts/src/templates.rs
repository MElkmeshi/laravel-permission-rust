use crate::{
    Error, Result,
    http::{ConditionalDirective, Request},
};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    sync::{Arc, RwLock},
};

pub type TemplateContext = BTreeMap<String, Value>;

enum Node {
    Text(String),
    Conditional {
        name: String,
        arguments: Vec<String>,
        yes: Vec<Node>,
        no: Vec<Node>,
    },
}

pub struct Template {
    nodes: Vec<Node>,
}

#[derive(Default)]
pub struct Templates(RwLock<BTreeMap<String, Arc<dyn ConditionalDirective>>>);

impl Templates {
    pub fn register(&self, name: &str, directive: Arc<dyn ConditionalDirective>) -> Result<()> {
        let mut directives = self
            .0
            .write()
            .map_err(|_| Error::Backend("template registry lock poisoned".into()))?;
        if directives.contains_key(name) {
            return Err(Error::Duplicate(name.into()));
        }
        directives.insert(name.into(), directive);
        Ok(())
    }

    pub fn compile(&self, source: &str) -> Result<Template> {
        let directives = self
            .0
            .read()
            .map_err(|_| Error::Backend("template registry lock poisoned".into()))?;
        fn block(
            source: &str,
            cursor: &mut usize,
            names: &BTreeMap<String, Arc<dyn ConditionalDirective>>,
        ) -> Result<(Vec<Node>, String)> {
            let mut nodes = Vec::new();
            while *cursor < source.len() {
                let rest = &source[*cursor..];
                let Some(start) = rest.find('@') else {
                    nodes.push(Node::Text(rest.into()));
                    *cursor = source.len();
                    break;
                };
                if start > 0 {
                    nodes.push(Node::Text(rest[..start].into()));
                    *cursor += start;
                }
                *cursor += 1;
                let name_len = source[*cursor..]
                    .bytes()
                    .take_while(u8::is_ascii_alphabetic)
                    .count();
                let name = source[*cursor..*cursor + name_len].to_owned();
                *cursor += name_len;
                if name == "else" || name.starts_with("end") {
                    return Ok((nodes, name));
                }
                if !names.contains_key(&name) {
                    nodes.push(Node::Text(format!("@{name}")));
                    continue;
                }
                let mut arguments = Vec::new();
                if source[*cursor..].starts_with('(') {
                    *cursor += 1;
                    let start = *cursor;
                    let mut depth = 0;
                    let mut quote = None;
                    let mut escape = false;
                    let mut end = None;
                    for (offset, character) in source[start..].char_indices() {
                        if escape {
                            escape = false;
                            continue;
                        }
                        if quote.is_some() && character == '\\' {
                            escape = true;
                            continue;
                        }
                        if let Some(current) = quote {
                            if character == current {
                                quote = None;
                            }
                            continue;
                        }
                        match character {
                            '\'' | '"' => quote = Some(character),
                            '(' | '[' => depth += 1,
                            ')' if depth == 0 => {
                                end = Some(start + offset);
                                break;
                            }
                            ')' | ']' => {
                                if depth == 0 {
                                    return Err(Error::Invalid(
                                        "unbalanced template arguments".into(),
                                    ));
                                }
                                depth -= 1;
                            }
                            _ => {}
                        }
                    }
                    let end = end
                        .ok_or_else(|| Error::Invalid("unterminated template arguments".into()))?;
                    arguments = split_arguments(&source[start..end])?;
                    *cursor = end + 1;
                }
                let (yes, terminator) = block(source, cursor, names)?;
                let (no, terminator) = if terminator == "else" {
                    block(source, cursor, names)?
                } else {
                    (Vec::new(), terminator)
                };
                if terminator != format!("end{name}") {
                    return Err(Error::Invalid(format!(
                        "expected @end{name}, found @{terminator}"
                    )));
                }
                nodes.push(Node::Conditional {
                    name,
                    arguments,
                    yes,
                    no,
                });
            }
            Ok((nodes, String::new()))
        }
        let (nodes, terminator) = block(source, &mut 0, &directives)?;
        if !terminator.is_empty() {
            return Err(Error::Invalid(format!("unexpected @{terminator}")));
        }
        Ok(Template { nodes })
    }

    pub fn render(
        &self,
        template: &Template,
        request: &Request,
        context: &TemplateContext,
    ) -> Result<String> {
        let directives = self
            .0
            .read()
            .map_err(|_| Error::Backend("template registry lock poisoned".into()))?;
        fn render(
            nodes: &[Node],
            directives: &BTreeMap<String, Arc<dyn ConditionalDirective>>,
            request: &Request,
            context: &TemplateContext,
            output: &mut String,
        ) -> Result<()> {
            for node in nodes {
                match node {
                    Node::Text(text) => output.push_str(text),
                    Node::Conditional {
                        name,
                        arguments,
                        yes,
                        no,
                    } => {
                        let arguments = arguments
                            .iter()
                            .map(|argument| value(argument, context))
                            .collect::<Result<Vec<_>>>()?;
                        let allowed = directives
                            .get(name)
                            .ok_or_else(|| Error::NotFound(name.clone()))?
                            .evaluate_values(request, &arguments)?;
                        render(
                            if allowed { yes } else { no },
                            directives,
                            request,
                            context,
                            output,
                        )?;
                    }
                }
            }
            Ok(())
        }
        let mut output = String::new();
        render(&template.nodes, &directives, request, context, &mut output)?;
        Ok(output)
    }
}

fn split_arguments(source: &str) -> Result<Vec<String>> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut quote = None;
    let mut depth = 0;
    let mut escape = false;
    for (offset, character) in source.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        if quote.is_some() && character == '\\' {
            escape = true;
            continue;
        }
        if let Some(current) = quote {
            if character == current {
                quote = None;
            }
            continue;
        }
        match character {
            '\'' | '"' => quote = Some(character),
            '[' => depth += 1,
            ']' => {
                if depth == 0 {
                    return Err(Error::Invalid("unbalanced template array".into()));
                }
                depth -= 1;
            }
            ',' if depth == 0 => {
                parts.push(source[start..offset].trim().into());
                start = offset + 1;
            }
            _ => {}
        }
    }
    if quote.is_some() || depth != 0 {
        return Err(Error::Invalid("unbalanced template arguments".into()));
    }
    if !source[start..].trim().is_empty() {
        parts.push(source[start..].trim().into());
    }
    Ok(parts)
}

fn value(argument: &str, context: &TemplateContext) -> Result<Value> {
    if let Some(variable) = argument.strip_prefix('$') {
        return context
            .get(variable)
            .cloned()
            .ok_or_else(|| Error::NotFound(format!("template variable {variable}")));
    }
    if let Some(string) = argument
        .strip_prefix('\'')
        .and_then(|string| string.strip_suffix('\''))
    {
        return Ok(Value::String(
            string.replace("\\'", "'").replace("\\\\", "\\"),
        ));
    }
    if let Some(array) = argument
        .strip_prefix('[')
        .and_then(|array| array.strip_suffix(']'))
    {
        return Ok(Value::Array(
            split_arguments(array)?
                .iter()
                .map(|argument| value(argument, context))
                .collect::<Result<Vec<_>>>()?,
        ));
    }
    Ok(serde_json::from_str(argument)?)
}
