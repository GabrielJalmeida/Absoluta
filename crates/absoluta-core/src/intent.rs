#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
    Show,
    Len,
}

impl Builtin {
    pub fn lookup(name: &str) -> Option<Self> {
        match name {
            "show" => Some(Self::Show),
            "len" => Some(Self::Len),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Show => "show",
            Self::Len => "len",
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

    #[test]
    fn resolves_len_builtin() {
        assert_eq!(Builtin::lookup("len"), Some(Builtin::Len));
        assert_eq!(Builtin::Len.name(), "len");
        assert_eq!(Builtin::lookup("Len"), None);
    }
}
