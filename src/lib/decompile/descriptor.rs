#![allow(dead_code)]

use anyhow::{anyhow, Result};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum FieldType {
    Bool,
    Byte,
    Char,
    Short,
    Int,
    Long,
    Float,
    Double,
    Object(String),
    Array(Box<FieldType>, u8),
}

impl FieldType {
    pub fn category(&self) -> u8 {
        match self {
            FieldType::Long | FieldType::Double => 2,
            _ => 1,
        }
    }

    pub fn slots(&self) -> usize {
        self.category() as usize
    }
}

fn unsynthesize(t: &FieldType) -> FieldType {
    match t {
        FieldType::Bool | FieldType::Byte | FieldType::Char | FieldType::Short => FieldType::Int,
        other => other.clone(),
    }
}

pub fn parse_field_descriptors(mut desc: &str, unsynth: bool) -> Result<Vec<FieldType>> {
    let mut fields = Vec::new();

    while !desc.is_empty() {
        let old_len = desc.len();
        desc = desc.trim_start_matches('[');
        let dim = old_len - desc.len();
        if dim > 255 {
            return Err(anyhow!("Dimension {} > 255 in descriptor", dim));
        }

        let (base, rest) = match desc.as_bytes().first() {
            None => return Err(anyhow!("Descriptor has [ at end")),
            Some(b'L') => {
                let s = &desc[1..];
                match s.find(';') {
                    Some(end) => (FieldType::Object(s[..end].to_string()), &s[end + 1..]),
                    None => return Err(anyhow!("Unmatched L in descriptor")),
                }
            }
            Some(&c) => {
                let ft = match c {
                    b'B' => FieldType::Byte,
                    b'C' => FieldType::Char,
                    b'D' => FieldType::Double,
                    b'F' => FieldType::Float,
                    b'I' => FieldType::Int,
                    b'J' => FieldType::Long,
                    b'S' => FieldType::Short,
                    b'Z' => FieldType::Bool,
                    _ => return Err(anyhow!("Unrecognized code {} in descriptor", c as char)),
                };
                (ft, &desc[1..])
            }
        };

        let field_type = if dim > 0 {
            let b = if unsynth && base == FieldType::Bool {
                FieldType::Byte
            } else {
                base
            };
            FieldType::Array(Box::new(b), dim as u8)
        } else if unsynth {
            unsynthesize(&base)
        } else {
            base
        };

        fields.push(field_type);
        desc = rest;
    }

    Ok(fields)
}

pub fn parse_field_descriptor(desc: &str, unsynth: bool) -> Result<FieldType> {
    let fields = parse_field_descriptors(desc, unsynth)?;
    match <[FieldType; 1]>::try_from(fields) {
        Ok([ft]) => Ok(ft),
        Err(v) => Err(anyhow!("Expected one field descriptor, found {}", v.len())),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MethodDescriptor {
    pub args: Vec<FieldType>,
    pub ret: Option<FieldType>,
}

pub fn parse_method_descriptor(desc: &str, unsynth: bool) -> Result<MethodDescriptor> {
    if !desc.starts_with('(') {
        return Err(anyhow!("Method descriptor does not start with ("));
    }

    let b = desc.as_bytes();
    let len = b.len();

    let mut lp_pos: Option<usize> = b.iter().rposition(|&c| c == b')');
    if b.last() == Some(&b';') {
        let lbound = b[1..len - 1].iter().rposition(|&c| c == b';').map_or(1, |i| i + 1);
        lp_pos = b[lbound..len - 1].iter().position(|&c| c == b')').map(|i| lbound + i);
    }
    let lp_pos = lp_pos
        .filter(|&p| b.get(p) == Some(&b')'))
        .ok_or_else(|| anyhow!("Unable to split method descriptor into args and return type"))?;

    let args = parse_field_descriptors(&desc[1..lp_pos], unsynth)?;
    let rval_str = &desc[lp_pos + 1..];
    let ret = if rval_str == "V" {
        None
    } else {
        Some(parse_field_descriptor(rval_str, unsynth)?)
    };
    Ok(MethodDescriptor { args, ret })
}

pub fn parse_unbound_method_descriptor(
    desc: &str,
    receiver: &str,
    is_static: bool,
    unsynth: bool,
) -> Result<MethodDescriptor> {
    let mut md = parse_method_descriptor(desc, unsynth)?;
    if !is_static {
        let mut args = Vec::with_capacity(md.args.len() + 1);
        args.push(FieldType::Object(receiver.to_string()));
        args.extend(md.args);
        md.args = args;
    }
    Ok(md)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_multidim_array() {
        assert_eq!(
            parse_field_descriptor("[[I", true).unwrap(),
            FieldType::Array(Box::new(FieldType::Int), 2)
        );
    }

    #[test]
    fn method_empty_args_object_return() {
        let md = parse_method_descriptor("()Ljava/util/function/Function;", true).unwrap();
        assert!(md.args.is_empty());
        assert_eq!(md.ret, Some(FieldType::Object("java/util/function/Function".to_string())));
    }

    #[test]
    fn method_object_arg_and_paren_in_return() {
        let md = parse_method_descriptor("(Ljava/lang/String;)Lfoo)bar;", true).unwrap();
        assert_eq!(md.args, vec![FieldType::Object("java/lang/String".to_string())]);
        assert_eq!(md.ret, Some(FieldType::Object("foo)bar".to_string())));
    }

    #[test]
    fn multiple_field_descriptors() {
        let fields = parse_field_descriptors("IJ[Ljava/lang/String;", true).unwrap();
        assert_eq!(
            fields,
            vec![
                FieldType::Int,
                FieldType::Long,
                FieldType::Array(Box::new(FieldType::Object("java/lang/String".to_string())), 1),
            ]
        );
    }

}
