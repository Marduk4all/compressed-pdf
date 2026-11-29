//! Minimal PDF object model and serializer.

use std::io::Write;

/// A PDF object.
#[derive(Clone, Debug, PartialEq)]
pub enum Obj {
    Null,
    Bool(bool),
    Int(i64),
    Real(f32),
    /// Name without the leading slash; must be plain ASCII without delimiters.
    Name(String),
    /// Literal string (bytes).
    Str(Vec<u8>),
    /// Hex string `<…>`.
    Hex(Vec<u8>),
    Array(Vec<Obj>),
    Dict(Dict),
    Ref(u32),
}

/// Dictionary preserving insertion order (deterministic output).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dict(pub Vec<(String, Obj)>);

impl Dict {
    pub fn new() -> Self {
        Dict(Vec::new())
    }
    pub fn set(&mut self, key: &str, v: Obj) -> &mut Self {
        if let Some(e) = self.0.iter_mut().find(|e| e.0 == key) {
            e.1 = v;
        } else {
            self.0.push((key.to_string(), v));
        }
        self
    }
    pub fn with(mut self, key: &str, v: Obj) -> Self {
        self.set(key, v);
        self
    }
}

pub fn name(s: &str) -> Obj {
    Obj::Name(s.to_string())
}

/// Formats a real as the shortest decimal that reads back as the same
/// `f32` (no exponent; copied font matrices keep their precision).
pub fn fmt_real(v: f32) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    let s = format!("{v}");
    if s == "-0" { "0".to_string() } else { s }
}

impl Obj {
    /// Serializes into `out`.
    pub fn write_to(&self, out: &mut Vec<u8>) {
        match self {
            Obj::Null => out.extend_from_slice(b"null"),
            Obj::Bool(b) => out.extend_from_slice(if *b { b"true" } else { b"false" }),
            Obj::Int(i) => {
                let _ = write!(out, "{i}");
            }
            Obj::Real(r) => out.extend_from_slice(fmt_real(*r).as_bytes()),
            Obj::Name(n) => {
                out.push(b'/');
                for ch in n.chars() {
                    let c = ch as u32;
                    let b = c as u8;
                    if c > 0xFF {
                        continue;
                    }
                    if (0x21..=0x7E).contains(&b) && !b"()<>[]{}/%#".contains(&b) {
                        out.push(b);
                    } else {
                        let _ = write!(out, "#{b:02X}");
                    }
                }
            }
            Obj::Str(s) => {
                out.push(b'(');
                for &c in s {
                    match c {
                        b'(' | b')' | b'\\' => {
                            out.push(b'\\');
                            out.push(c);
                        }
                        // A raw CR would be read back as LF.
                        b'\r' => out.extend_from_slice(b"\\r"),
                        _ => out.push(c),
                    }
                }
                out.push(b')');
            }
            Obj::Hex(h) => {
                out.push(b'<');
                for b in h {
                    let _ = write!(out, "{b:02X}");
                }
                out.push(b'>');
            }
            Obj::Array(a) => {
                out.push(b'[');
                for (i, o) in a.iter().enumerate() {
                    if i > 0 {
                        out.push(b' ');
                    }
                    o.write_to(out);
                }
                out.push(b']');
            }
            Obj::Dict(d) => {
                out.extend_from_slice(b"<<");
                for (k, v) in &d.0 {
                    out.push(b'/');
                    out.extend_from_slice(k.as_bytes());
                    out.push(b' ');
                    v.write_to(out);
                }
                out.extend_from_slice(b">>");
            }
            Obj::Ref(id) => {
                let _ = write!(out, "{id} 0 R");
            }
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut v = Vec::new();
        self.write_to(&mut v);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes() {
        let d = Dict::new().with("Type", name("Page")).with(
            "A",
            Obj::Array(vec![Obj::Int(0), Obj::Real(1.5), Obj::Ref(3)]),
        );
        assert_eq!(Obj::Dict(d).to_bytes(), b"<</Type /Page/A [0 1.5 3 0 R]>>");
        assert_eq!(Obj::Str(b"a(b)".to_vec()).to_bytes(), b"(a\\(b\\))");
        assert_eq!(fmt_real(595.2756), "595.2756");
        assert_eq!(fmt_real(2.0), "2");
        assert_eq!(fmt_real(0.000005), "0.000005");
        assert_eq!(fmt_real(-0.0), "0");
    }
}
