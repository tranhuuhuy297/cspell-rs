//! YAML as cspell reads it: the core schema of YAML 1.2, the first document, the last of equal keys.
use anyhow::{Result, anyhow, bail};
use rustc_hash::FxHashMap;
use saphyr_parser::{Event, Parser, ScalarStyle, Tag};
use serde_json::{Map, Number, Value};

const MAX_DEPTH: usize = 500;
/// Bytes that aliases may add; a small file could otherwise fill the memory.
const MAX_COPIED: usize = 64 << 20;

enum Open {
    List(Vec<Value>),
    Map(Map<String, Value>, Option<String>),
}

pub fn parse(text: &str) -> Result<Value> {
    let mut stack: Vec<(Open, usize)> = vec![];
    let mut anchors: FxHashMap<usize, Value> = Default::default();
    let mut left = MAX_COPIED;
    for event in Parser::new_from_str(text) {
        let (event, _) = event.map_err(|e| match e.to_string() {
            e if e.starts_with("recursion limit") => anyhow!("Too many nested values"),
            e => anyhow!(e),
        })?;
        let (value, anchor) = match event {
            Event::SequenceStart(anchor, _) => {
                stack.push((Open::List(vec![]), anchor));
                (None, 0)
            }
            Event::MappingStart(anchor, _) => {
                stack.push((Open::Map(Map::new(), None), anchor));
                (None, 0)
            }
            Event::SequenceEnd | Event::MappingEnd => match stack.pop() {
                Some((Open::List(list), anchor)) => (Some(Value::Array(list)), anchor),
                Some((Open::Map(map, _), anchor)) => (Some(Value::Object(map)), anchor),
                None => bail!("Unexpected end of a value"),
            },
            Event::Scalar(text, style, anchor, tag) => (Some(scalar(&text, style, tag.as_deref())), anchor),
            Event::Alias(id) => {
                let value = anchors.get(&id).ok_or_else(|| anyhow!("A value contains itself"))?;
                (Some(copy(value, &mut left)?), 0)
            }
            Event::DocumentEnd => break,
            _ => (None, 0),
        };
        if stack.len() > MAX_DEPTH {
            bail!("Too many nested values");
        }
        let Some(value) = value else { continue };
        if anchor != 0 {
            anchors.insert(anchor, copy(&value, &mut left)?);
        }
        match stack.last_mut() {
            None => return Ok(value),
            Some((Open::List(list), _)) => list.push(value),
            Some((Open::Map(map, key), _)) => match key.take() {
                None => *key = Some(key_text(value)?),
                Some(key) => {
                    map.insert(key, value);
                }
            },
        }
    }
    Ok(Value::Null)
}

fn copy(value: &Value, left: &mut usize) -> Result<Value> {
    take(value, left)?;
    Ok(value.clone())
}

/// Takes the size of a value from what is left.
fn take(value: &Value, left: &mut usize) -> Result<()> {
    let text = if let Value::String(s) = value { s.len() } else { 0 };
    *left = left.checked_sub(64 + text).ok_or_else(|| anyhow!("The aliases repeat too much"))?;
    match value {
        Value::Array(list) => list.iter().try_for_each(|v| take(v, left)),
        Value::Object(map) => map.iter().try_for_each(|(k, v)| {
            *left = left.saturating_sub(k.len());
            take(v, left)
        }),
        _ => Ok(()),
    }
}

/// The key that JavaScript makes from a value.
fn key_text(value: Value) -> Result<String> {
    Ok(match value {
        Value::String(s) => s,
        Value::Null => String::new(),
        Value::Bool(_) | Value::Number(_) => value.to_string(),
        _ => bail!("A list or map cannot be a key"),
    })
}

fn scalar(text: &str, style: ScalarStyle, tag: Option<&Tag>) -> Value {
    let plain = match tag {
        Some(tag) => tag.is_yaml_core_schema() && matches!(tag.suffix.as_str(), "null" | "bool" | "int" | "float"),
        None => style == ScalarStyle::Plain,
    };
    if !plain {
        return text.into();
    }
    match text {
        "" | "~" | "null" | "Null" | "NULL" => Value::Null,
        "true" | "True" | "TRUE" => true.into(),
        "false" | "False" | "FALSE" => false.into(),
        // JSON has no such numbers.
        ".nan" | ".NaN" | ".NAN" => Value::Null,
        _ if matches!(text.trim_start_matches(['+', '-']), ".inf" | ".Inf" | ".INF") && text.len() < 6 => Value::Null,
        _ => number(text).unwrap_or_else(|| text.into()),
    }
}

fn number(text: &str) -> Option<Value> {
    for (start, radix) in [("0x", 16), ("0o", 8)] {
        if let Some(digits) = text.strip_prefix(start) {
            return digits.bytes().all(|b| (b as char).is_digit(radix)).then(|| u64::from_str_radix(digits, radix).ok())?.map(Into::into);
        }
    }
    let body = text.strip_prefix(['+', '-']).unwrap_or(text);
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let (mantissa, exponent) = body.split_once(['e', 'E']).map_or((body, None), |(m, e)| (m, Some(e)));
    let (whole, part) = mantissa.split_once('.').map_or((mantissa, None), |(w, p)| (w, Some(p)));
    if !digits(whole) || !digits(part.unwrap_or("")) || whole.is_empty() && part.unwrap_or("").is_empty() {
        return None;
    }
    if let Some(e) = exponent {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        if e.is_empty() || !digits(e) {
            return None;
        }
    }
    if part.is_none() && exponent.is_none() && let Ok(n) = text.parse::<i64>() {
        return Some(n.into());
    }
    Some(Number::from_f64(text.parse().ok()?).map_or(Value::Null, Value::Number))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn values_of_the_core_schema() {
        let same = |text: &str, value: Value| assert_eq!(parse(text).unwrap(), value, "{text}");
        same("[yes, no, on, y, n, tRue]", json!(["yes", "no", "on", "y", "n", "tRue"]));
        same("[true, False, NULL, ~, 'true', \"1\"]", json!([true, false, null, null, "true", "1"]));
        same("[1, +1, 017, 0x1F, 0o17, .5, 1e3, 1_000, 0b11, 1e, .]", json!([1, 1, 17, 31, 15, 0.5, 1e3, "1_000", "0b11", "1e", "."]));
        same("[.inf, -.INF, .nan, 1e400, +-.inf, 2024-01-01]", json!([null, null, null, null, "+-.inf", "2024-01-01"]));
        same("[!!str 1, !!int '3', !foo 4]", json!(["1", 3, "4"]));
        same("a: 1\nb: 2\na: 3\n", json!({"a": 3, "b": 2}));
        same("1: a\ntrue: b\nnull: c\n", json!({"1": "a", "true": "b", "": "c"}));
        same("a: &x [p]\nb: *x\n", json!({"a": ["p"], "b": ["p"]}));
        same("a: 1\n---\nb: 2\n", json!({"a": 1}));
        same("# nothing\n", Value::Null);
    }

    #[test]
    fn hostile_texts_end_early() {
        let fails = |text: &str, message: &str| assert!(parse(text).unwrap_err().to_string().contains(message), "{message}");
        fails(&"[".repeat(200_000), "nested");
        fails(&"- ".repeat(200_000), "nested");
        fails(&"{a: ".repeat(100_000), "nested");
        fails("a: &a [*a]", "contains itself");
        fails(&format!("s: &s '{}'\nx: [{}]", "a".repeat(1 << 20), "*s,".repeat(1000)), "repeat too much");
        let mut bomb = "a0: &a0 [x]\n".to_owned();
        (1..12).for_each(|i| bomb += &format!("a{i}: &a{i} [{}]\n", vec![format!("*a{}", i - 1); 9].join(",")));
        fails(&bomb, "repeat too much");
    }
}
