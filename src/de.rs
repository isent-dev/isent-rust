//! Lenient deserializers for the wire format.

use serde::{Deserialize, Deserializer};

#[derive(Deserialize)]
#[serde(untagged)]
enum IntOrString {
    Int(i64),
    Float(f64),
    String(String),
}

fn to_int<E: serde::de::Error>(value: IntOrString) -> Result<i64, E> {
    match value {
        IntOrString::Int(n) => Ok(n),
        // Whole numbers only; the spec types these as integers.
        IntOrString::Float(f) if f.fract() == 0.0 && f.abs() < 9.0e15 => Ok(f as i64),
        IntOrString::Float(f) => Err(E::custom(format!("expected an integer, got {f}"))),
        IntOrString::String(s) => {
            s.trim().parse::<i64>().map_err(|_| E::custom(format!("expected an integer, got {s:?}")))
        }
    }
}

/// An integer sent as a JSON number or as a numeric string (the spec allows both).
pub(crate) fn int<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
    to_int(IntOrString::deserialize(deserializer)?)
}

/// Like [`int`], for a nullable field.
pub(crate) fn opt_int<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<i64>, D::Error> {
    Option::<IntOrString>::deserialize(deserializer)?.map(to_int).transpose()
}

/// A field that may be absent (`None`), `null` (`Some(None)`) or set (`Some(Some(_))`).
pub(crate) fn nullable<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

#[derive(Deserialize)]
#[serde(untagged)]
enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl From<OneOrMany> for Vec<String> {
    fn from(value: OneOrMany) -> Self {
        match value {
            OneOrMany::One(one) => vec![one],
            OneOrMany::Many(many) => many,
        }
    }
}

/// A list of addresses, or a single address read as a list of one.
pub(crate) fn one_or_many<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
    OneOrMany::deserialize(deserializer).map(Into::into)
}

/// [`one_or_many`] for an optional field.
pub(crate) fn opt_one_or_many<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Vec<String>>, D::Error> {
    Option::<OneOrMany>::deserialize(deserializer).map(|v| v.map(Into::into))
}
