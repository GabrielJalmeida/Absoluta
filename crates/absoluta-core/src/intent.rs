#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
    Show,
}

impl Builtin {
    pub fn lookup(name: &str) -> Option<Self> {
        match name {
            "show" => Some(Self::Show),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Show => "show",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_builtin_names() {
        assert_eq!(Builtin::lookup("show"), Some(Builtin::Show));

        assert_eq!(Builtin::lookup("Show"), None);

        assert_eq!(Builtin::lookup("custom"), None);

        assert_eq!(Builtin::Show.name(), "show");
    }
}
