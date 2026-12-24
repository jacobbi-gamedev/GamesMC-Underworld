//! Validated names. Every accepted [`Id`] is also a valid Horizon identifier.
use std::{error::Error, fmt, str::FromStr};

/// A plain name of 1 to 64 characters from `a-z`, `0-9` and `_`, the form Horizon requires of a
/// mod id. Used for our namespace, features and kinds of definition.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Name(Box<str>);

/// A full identifier such as `underforge:rough_screen`. The namespace is never implied.
///
/// Both parts allow `a-z`, `0-9`, `_`, `-` and `.`, and the path also allows `/` between
/// segments. Empty, `.` and `..` segments are refused because paths can become file names.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Id {
    namespace: Box<str>,
    path: Box<str>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IdError {
    Name,
    MissingNamespace,
    Namespace,
    Path,
}

impl Name {
    pub const MAX_LEN: usize = 64;

    pub fn new(text: &str) -> Result<Self, IdError> {
        let valid = (1..=Self::MAX_LEN).contains(&text.len())
            && text
                .bytes()
                .all(|c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'_'));
        if valid {
            Ok(Self(text.into()))
        } else {
            Err(IdError::Name)
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Id {
    pub fn new(namespace: &str, path: &str) -> Result<Self, IdError> {
        if !is_segment(namespace) {
            return Err(IdError::Namespace);
        }
        if !path.split('/').all(is_segment) {
            return Err(IdError::Path);
        }
        Ok(Self {
            namespace: namespace.into(),
            path: path.into(),
        })
    }

    pub fn namespace(&self) -> &str {
        &self.namespace
    }

    pub fn path(&self) -> &str {
        &self.path
    }
}

fn is_segment(text: &str) -> bool {
    !matches!(text, "" | "." | "..")
        && text
            .bytes()
            .all(|c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.'))
}

impl FromStr for Name {
    type Err = IdError;

    fn from_str(text: &str) -> Result<Self, IdError> {
        Self::new(text)
    }
}

impl FromStr for Id {
    type Err = IdError;

    fn from_str(text: &str) -> Result<Self, IdError> {
        let (namespace, path) = text.split_once(':').ok_or(IdError::MissingNamespace)?;
        Self::new(namespace, path)
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.namespace, self.path)
    }
}

impl fmt::Display for IdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Name => "a name needs 1 to 64 characters from a-z, 0-9 and _",
            Self::MissingNamespace => "an identifier needs a namespace, as in `underforge:light`",
            Self::Namespace => "an identifier namespace needs characters from a-z, 0-9, _, - and .",
            Self::Path => {
                "an identifier path needs segments of a-z, 0-9, _, - and ., separated by /"
            }
        })
    }
}

impl Error for IdError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_follow_the_mod_id_rule() {
        for good in ["a", "underforge", "tier_2", &"x".repeat(64)] {
            assert_eq!(Name::new(good).unwrap().as_str(), good);
        }
        for bad in ["", "Reed", "a-b", "a.b", "a:b", "é", &"x".repeat(65)] {
            assert_eq!(Name::new(bad), Err(IdError::Name), "{bad:?}");
        }
    }

    #[test]
    fn ids_round_trip_through_text() {
        for text in ["underforge:light", "a-b.c:tools/tier_2/wedge.v1"] {
            assert_eq!(text.parse::<Id>().unwrap().to_string(), text);
        }
        let id: Id = "underforge:tools/wedge".parse().unwrap();
        assert_eq!((id.namespace(), id.path()), ("underforge", "tools/wedge"));
    }

    #[test]
    fn malformed_ids_name_the_faulty_part() {
        for (text, error) in [
            ("light", IdError::MissingNamespace),
            ("", IdError::MissingNamespace),
            (":light", IdError::Namespace),
            ("..:light", IdError::Namespace),
            ("a/b:light", IdError::Namespace),
            ("Under:light", IdError::Namespace),
            ("underforge:", IdError::Path),
            ("underforge:a:b", IdError::Path),
            ("underforge:a//b", IdError::Path),
            ("underforge:/a", IdError::Path),
            ("underforge:a/", IdError::Path),
            ("underforge:a/../b", IdError::Path),
            ("underforge:a b", IdError::Path),
        ] {
            assert_eq!(text.parse::<Id>(), Err(error), "{text:?}");
        }
    }
}
