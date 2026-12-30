//! A text that is told and never printed.

use serde::Deserialize;

/// A secret that somebody tells. It is never printed.
#[derive(Clone, PartialEq, Eq, Deserialize)]
pub struct Told(pub String);

impl std::fmt::Debug for Told {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("hidden")
    }
}
