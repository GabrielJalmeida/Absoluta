use crate::syntax::ScalarType;
use crate::types::Type;

/// Direct host effects; an empty effect slice denotes a pure operation.
/// These descriptors are metadata, not authorization or an effect analysis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    ConsoleRead,
    ConsoleWrite,
    FileRead,
    FileWriteNew,
    AiInvoke,
}

impl Effect {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ConsoleRead => "console.read",
            Self::ConsoleWrite => "console.write",
            Self::FileRead => "fs.read",
            Self::FileWriteNew => "fs.write.new",
            Self::AiInvoke => "ai.invoke",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgumentTypes {
    Printable,
    List,
    ListOrTable,
    /// Scalar or nominal list; tables are not lists for transitions.
    AnyList,
    AnyListOrTable,
    /// Exact element of the first list argument, checked relationally.
    ElementOfFirstList,
    TextOrTable,
    Exact(Type),
}

impl ArgumentTypes {
    pub fn accepts(self, ty: Type) -> bool {
        match self {
            Self::Printable => ty.is_printable(),
            Self::List => ty.list_element().is_some(),
            Self::ListOrTable => ty.list_element().is_some() || ty.table_schema().is_some(),
            Self::AnyList => ty.element_type().is_some(),
            Self::AnyListOrTable => ty.element_type().is_some() || ty.table_schema().is_some(),
            Self::ElementOfFirstList => ty.as_scalar().is_some() || matches!(ty, Type::Model(_)),
            Self::TextOrTable => ty == Type::Text || ty.table_schema().is_some(),
            Self::Exact(expected) => ty == expected,
        }
    }

    pub(crate) fn accepts_table(self) -> bool {
        matches!(
            self,
            Self::Printable
                | Self::ListOrTable
                | Self::AnyListOrTable
                | Self::TextOrTable
                | Self::Exact(Type::Table(_))
        )
    }

    pub(crate) fn accepts_model_list(self) -> bool {
        matches!(self, Self::AnyList | Self::AnyListOrTable)
    }

    /// Only a concrete expected list type can determine the element
    /// type of an otherwise ambiguous empty list.
    pub fn list_context(self) -> Option<ScalarType> {
        match self {
            Self::Exact(ty) => ty.list_element(),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParameterSpec {
    pub types: ArgumentTypes,
    pub diagnostic: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinResult {
    Exact(Type),
    /// Immutable list transitions preserve the first argument's exact type.
    FirstArgument,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuiltinSpec {
    pub name: &'static str,
    pub parameters: &'static [ParameterSpec],
    pub result: BuiltinResult,
    pub effects: &'static [Effect],
    /// Ordered labels after the first positional argument of a command.
    pub command_options: &'static [&'static str],
}

impl BuiltinSpec {
    pub fn arity_error(self) -> String {
        match self.parameters.len() {
            1 => format!("{} expects exactly one argument", self.name),
            count => format!("{} expects exactly {count} arguments", self.name),
        }
    }

    /// Check a typed invocation without evaluating its arguments.
    pub fn accepts_signature(
        self,
        arguments: impl ExactSizeIterator<Item = Type>,
        result: Type,
    ) -> bool {
        let arguments: Vec<Type> = arguments.collect();
        if arguments.len() != self.parameters.len()
            || !arguments
                .iter()
                .zip(self.parameters)
                .all(|(argument, parameter)| parameter.types.accepts(*argument))
        {
            return false;
        }
        match self.result {
            BuiltinResult::Exact(expected) => expected == result,
            BuiltinResult::FirstArgument => {
                let Some(first) = arguments.first().copied() else {
                    return false;
                };
                if first != result || first.element_type().is_none() {
                    return false;
                }
                self.parameters
                    .iter()
                    .enumerate()
                    .all(|(index, parameter)| {
                        parameter.types != ArgumentTypes::ElementOfFirstList
                            || arguments.get(index).copied() == first.element_type()
                    })
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Builtin {
    Show,
    Len,
    Append,
    Replace,
    Remove,
    Read,
    Save,
    // A simulated catalog extension, compiled only into Core unit tests.
    #[cfg(test)]
    Rf06Probe,
}

static SHOW: BuiltinSpec = BuiltinSpec {
    name: "show",
    parameters: &[ParameterSpec {
        types: ArgumentTypes::Printable,
        diagnostic: "show expects Int, Float, Text, Bool, a list, a table or an inspected document",
    }],
    result: BuiltinResult::Exact(Type::Unit),
    effects: &[Effect::ConsoleWrite],
    command_options: &[],
};

static LEN: BuiltinSpec = BuiltinSpec {
    name: "len",
    parameters: &[ParameterSpec {
        types: ArgumentTypes::AnyListOrTable,
        diagnostic: "len expects a list or a table",
    }],
    result: BuiltinResult::Exact(Type::Int),
    effects: &[],
    command_options: &[],
};

static APPEND: BuiltinSpec = BuiltinSpec {
    name: "append",
    parameters: &[
        ParameterSpec {
            types: ArgumentTypes::AnyList,
            diagnostic: "append expects a list as its first argument",
        },
        ParameterSpec {
            types: ArgumentTypes::ElementOfFirstList,
            diagnostic: "append expects an item with the exact list element type",
        },
    ],
    result: BuiltinResult::FirstArgument,
    effects: &[],
    command_options: &[],
};

static REPLACE: BuiltinSpec = BuiltinSpec {
    name: "replace",
    parameters: &[
        ParameterSpec {
            types: ArgumentTypes::AnyList,
            diagnostic: "replace expects a list as its first argument",
        },
        ParameterSpec {
            types: ArgumentTypes::Exact(Type::Int),
            diagnostic: "replace expects an Int index",
        },
        ParameterSpec {
            types: ArgumentTypes::ElementOfFirstList,
            diagnostic: "replace expects an item with the exact list element type",
        },
    ],
    result: BuiltinResult::FirstArgument,
    effects: &[],
    command_options: &[],
};

static REMOVE: BuiltinSpec = BuiltinSpec {
    name: "remove",
    parameters: &[
        ParameterSpec {
            types: ArgumentTypes::AnyList,
            diagnostic: "remove expects a list as its first argument",
        },
        ParameterSpec {
            types: ArgumentTypes::Exact(Type::Int),
            diagnostic: "remove expects an Int index",
        },
    ],
    result: BuiltinResult::FirstArgument,
    effects: &[],
    command_options: &[],
};

// Static signatures only; the evaluator and capability gateway deliberately
// do not expose a filesystem adapter until E05 is homologated.
static READ: BuiltinSpec = BuiltinSpec {
    name: "read",
    parameters: &[ParameterSpec {
        types: ArgumentTypes::Exact(Type::Text),
        diagnostic: "read expects a Text path",
    }],
    result: BuiltinResult::Exact(Type::Text),
    effects: &[Effect::FileRead],
    command_options: &[],
};

static SAVE: BuiltinSpec = BuiltinSpec {
    name: "save",
    parameters: &[
        ParameterSpec {
            types: ArgumentTypes::TextOrTable,
            diagnostic: "save expects Text or a table",
        },
        ParameterSpec {
            types: ArgumentTypes::Exact(Type::Text),
            diagnostic: "save expects a Text destination",
        },
    ],
    result: BuiltinResult::Exact(Type::Unit),
    effects: &[Effect::FileWriteNew],
    command_options: &["to"],
};

#[cfg(test)]
static RF06_PROBE: BuiltinSpec = BuiltinSpec {
    name: "rf06_probe",
    parameters: &[
        ParameterSpec {
            types: ArgumentTypes::Exact(Type::Int),
            diagnostic: "rf06_probe expects Int as its first argument",
        },
        ParameterSpec {
            types: ArgumentTypes::Exact(Type::Bool),
            diagnostic: "rf06_probe expects Bool as its second argument",
        },
    ],
    result: BuiltinResult::Exact(Type::Int),
    effects: &[],
    command_options: &[],
};

/// All native signatures are registered here. Filesystem signatures are
/// static-only until the authorized evaluator/adapter is homologated.
pub const BUILTINS: &[Builtin] = &[
    Builtin::Show,
    Builtin::Len,
    Builtin::Append,
    Builtin::Replace,
    Builtin::Remove,
    Builtin::Read,
    Builtin::Save,
    #[cfg(test)]
    Builtin::Rf06Probe,
];

impl Builtin {
    pub fn lookup(name: &str) -> Option<Self> {
        BUILTINS
            .iter()
            .copied()
            .find(|builtin| builtin.name() == name)
    }

    pub fn spec(self) -> &'static BuiltinSpec {
        match self {
            Self::Show => &SHOW,
            Self::Len => &LEN,
            Self::Append => &APPEND,
            Self::Replace => &REPLACE,
            Self::Remove => &REMOVE,
            Self::Read => &READ,
            Self::Save => &SAVE,
            #[cfg(test)]
            Self::Rf06Probe => &RF06_PROBE,
        }
    }

    pub fn name(self) -> &'static str {
        self.spec().name
    }

    pub fn is_list_transition(self) -> bool {
        matches!(self, Self::Append | Self::Replace | Self::Remove)
    }
}

/// Direct effects of an ask statement, excluding effects of evaluating
/// the optional prompt expression. Ask is a binding primitive, not a
/// callable builtin. A prompt adds output before the read.
pub fn ask_effects(has_prompt: bool) -> &'static [Effect] {
    if has_prompt {
        &[Effect::ConsoleWrite, Effect::ConsoleRead]
    } else {
        &[Effect::ConsoleRead]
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

    #[test]
    fn catalog_names_are_unique_and_roundtrip() {
        for (index, builtin) in BUILTINS.iter().copied().enumerate() {
            assert_eq!(Builtin::lookup(builtin.name()), Some(builtin));
            assert!(
                !BUILTINS[..index]
                    .iter()
                    .any(|other| other.name() == builtin.name())
            );
        }
        assert!(Builtin::lookup("ask").is_none());
    }

    #[test]
    fn signatures_cover_the_complete_s2_type_domain() {
        let show = Builtin::Show.spec();
        let len = Builtin::Len.spec();
        for ty in Type::ALL {
            assert_eq!(
                show.accepts_signature([ty].into_iter(), Type::Unit),
                ty != Type::Unit
            );
            assert_eq!(
                len.accepts_signature([ty].into_iter(), Type::Int),
                ty.list_element().is_some()
            );
        }
        assert!(!show.accepts_signature([Type::Int].into_iter(), Type::Int));
        assert!(!len.accepts_signature([].into_iter(), Type::Int));
        assert!(!show.accepts_signature([Type::Int, Type::Int].into_iter(), Type::Unit));
        assert!(
            Builtin::Rf06Probe
                .spec()
                .accepts_signature([Type::Int, Type::Bool].into_iter(), Type::Int)
        );
        assert!(
            !Builtin::Rf06Probe
                .spec()
                .accepts_signature([Type::Bool, Type::Int].into_iter(), Type::Int)
        );
    }

    #[test]
    fn describes_direct_effects_without_authorizing_io() {
        assert_eq!(Builtin::Show.spec().effects, &[Effect::ConsoleWrite]);
        assert!(Builtin::Len.spec().effects.is_empty());
        assert!(Builtin::Rf06Probe.spec().effects.is_empty());
        assert_eq!(ask_effects(false), &[Effect::ConsoleRead]);
        assert_eq!(
            ask_effects(true),
            &[Effect::ConsoleWrite, Effect::ConsoleRead]
        );
    }

    #[test]
    fn only_concrete_list_signatures_supply_empty_list_context() {
        assert_eq!(ArgumentTypes::List.list_context(), None);
        assert_eq!(ArgumentTypes::Printable.list_context(), None);
        assert_eq!(ArgumentTypes::Exact(Type::Int).list_context(), None);
        assert_eq!(
            ArgumentTypes::Exact(Type::List(ScalarType::Text)).list_context(),
            Some(ScalarType::Text)
        );
    }
}
