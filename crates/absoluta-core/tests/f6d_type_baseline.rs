//! F6d.0 / E1 characterization: existing checked list types are useful
//! internally but still refused by the experimental scalar service boundary.
//! No new syntax, public type, invocation API, wire format or effect.

use absoluta_core::backend_contract::{ContractError, ScalarContract, ScalarKind};
use absoluta_core::backend_invoke::{InvokeError, PureBundle};
use absoluta_core::{
    FileId, ScalarType, SourceFile, Type, check_program, lower_program, parse_program,
    resolve_program,
};

#[test]
fn existing_list_signatures_are_checked_but_remain_outside_scalar_admission() {
    let fixtures = [
        (ScalarType::Int, ScalarKind::Int, "int", "[1, 2]"),
        (ScalarType::Float, ScalarKind::Float, "float", "[1.25, 2.5]"),
        (ScalarType::Text, ScalarKind::Text, "text", "[\"a\", \"b\"]"),
        (ScalarType::Bool, ScalarKind::Bool, "bool", "[true, false]"),
    ];
    for (element, kind, annotation, literal) in fixtures {
        // Use the current inference grammar, not a speculative List<T>
        // annotation or a new domain declaration syntax.
        let text = format!(
            "fn first(items):\n    return items[0]\nfn make():\n    return {literal}\nfn same({annotation} value) -> {annotation}:\n    value\nx = first({literal})\ny = make()"
        );
        let source = SourceFile::from_bytes(
            FileId::new(1),
            "f6d_type_baseline.abs".into(),
            text.into_bytes(),
        )
        .unwrap();
        let program =
            check_program(resolve_program(lower_program(parse_program(&source).unwrap())).unwrap())
                .unwrap();
        let first = &program.functions()[0];
        let make = &program.functions()[1];
        let same = &program.functions()[2];
        assert_eq!(first.parameter_types(), &[Type::List(element)]);
        assert_eq!(first.return_type(), Type::from_scalar(element));
        assert_eq!(make.return_type(), Type::List(element));
        assert_eq!(
            ScalarContract::from_checked(&program, first),
            Err(ContractError::UnsupportedParameter { index: 0 })
        );
        assert_eq!(
            ScalarContract::from_checked(&program, make),
            Err(ContractError::UnsupportedReturn)
        );
        assert!(matches!(
            PureBundle::new(&program, &[same, first]),
            Err(InvokeError::Contract(ContractError::UnsupportedParameter {
                index: 0
            }))
        ));
        assert!(matches!(
            PureBundle::new(&program, &[same, make]),
            Err(InvokeError::Contract(ContractError::UnsupportedReturn))
        ));
        let bundle = PureBundle::new(&program, &[same]).unwrap();
        assert_eq!(
            bundle.entrypoint(same).unwrap().contract().parameters(),
            &[kind]
        );
        assert!(matches!(
            bundle.entrypoint(first),
            Err(InvokeError::NotAllowlisted)
        ));
        assert!(matches!(
            bundle.entrypoint(make),
            Err(InvokeError::NotAllowlisted)
        ));
    }
}
