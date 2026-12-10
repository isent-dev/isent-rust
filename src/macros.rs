//! Internal macros: string enums that keep unknown values, and chainable setters for request types.

/// A string enum of the wire format. Values this version does not know are kept in `Unknown`, so a new value from
/// the API never breaks deserialization.
macro_rules! string_enum {
    (
        $(#[$meta:meta])*
        $name:ident {
            $( $(#[$vmeta:meta])* $variant:ident = $value:literal, )+
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum $name {
            $( $(#[$vmeta])* #[doc = concat!("`", $value, "`")] $variant, )+
            /// A value this version of the SDK does not know yet, kept as sent.
            Unknown(String),
        }

        impl $name {
            /// The value as it is on the wire.
            pub fn as_str(&self) -> &str {
                match self {
                    $( Self::$variant => $value, )+
                    Self::Unknown(value) => value,
                }
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                match value {
                    $( $value => Self::$variant, )+
                    other => Self::Unknown(other.to_owned()),
                }
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self::from(value.as_str())
            }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl ::serde::Serialize for $name {
            fn serialize<S: ::serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> ::serde::Deserialize<'de> for $name {
            fn deserialize<D: ::serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let value = <::std::borrow::Cow<'de, str>>::deserialize(deserializer)?;
                Ok(Self::from(value.as_ref()))
            }
        }
    };
}

/// Chainable setters for the optional fields of a request type.
///
/// `name: Type` makes `fn name(self, impl Into<Type>)` for an `Option<Type>` field. `nullable name / clear_name: Type`
/// does the same for an `Option<Option<Type>>` field, plus `fn clear_name(self)`, which sends `null`.
macro_rules! setters {
    (
        $ty:ident {
            $( $field:ident : $fty:ty ),* $(,)?
        }
        $( nullable { $( $nfield:ident / $clear:ident : $nfty:ty ),* $(,)? } )?
    ) => {
        impl $ty {
            $(
                #[doc = concat!("Sets `", stringify!($field), "`.")]
                #[must_use]
                pub fn $field(mut self, value: impl Into<$fty>) -> Self {
                    self.$field = Some(value.into());
                    self
                }
            )*
            $($(
                #[doc = concat!("Sets `", stringify!($nfield), "`.")]
                #[must_use]
                pub fn $nfield(mut self, value: impl Into<$nfty>) -> Self {
                    self.$nfield = Some(Some(value.into()));
                    self
                }

                #[doc = concat!("Sends `", stringify!($nfield), ": null`, which clears it.")]
                #[must_use]
                pub fn $clear(mut self) -> Self {
                    self.$nfield = Some(None);
                    self
                }
            )*)?
        }
    };
}
