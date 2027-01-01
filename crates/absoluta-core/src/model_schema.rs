//! Program-local model declarations and nominal identities. Schemas grant no effects.

use crate::syntax::FieldAnnotation;
use crate::{Diagnostic, DiagnosticCode, ModelDecl, ScalarType, Span, Type};

pub const MAX_MODELS: usize = 256;
pub const MAX_MODEL_FIELDS: usize = 64;
pub const MAX_MODEL_DEPTH: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelId(u16);

impl ModelId {
    pub fn index(self) -> usize {
        usize::from(self.0)
    }

    pub(crate) fn from_index(index: usize) -> Self {
        Self(u16::try_from(index).expect("model index fits u16"))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ModelField {
    name: String,
    name_span: Span,
    ty: Type,
}

impl ModelField {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn name_span(&self) -> Span {
        self.name_span
    }

    pub fn ty(&self) -> Type {
        self.ty
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ModelSchema {
    id: ModelId,
    name: String,
    fields: Vec<ModelField>,
}

impl ModelSchema {
    pub fn id(&self) -> ModelId {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn fields(&self) -> &[ModelField] {
        &self.fields
    }

    pub fn field(&self, name: &str) -> Option<&ModelField> {
        self.fields.iter().find(|field| field.name == name)
    }
}

/// Registration is private; callers can only inspect validated declarations.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ModelRegistry {
    schemas: Vec<ModelSchema>,
}

impl ModelRegistry {
    pub fn schemas(&self) -> &[ModelSchema] {
        &self.schemas
    }

    /// IDs are local indices, not transferable identities between programs.
    pub fn get(&self, id: ModelId) -> Option<&ModelSchema> {
        self.schemas.get(id.index())
    }

    pub fn find(&self, name: &str) -> Option<&ModelSchema> {
        self.schemas.iter().find(|schema| schema.name == name)
    }

    pub(crate) fn reserve_named(
        &mut self,
        model: &ModelDecl,
        name: &str,
    ) -> Result<ModelId, Diagnostic> {
        if self.find(name).is_some()
            || ScalarType::from_keyword(&model.name).is_some()
            || matches!(
                model.name.as_str(),
                "model" | "list" | "optional" | "result" | "use"
            )
        {
            return Err(Diagnostic::error(
                DiagnosticCode::NameConflict,
                format!(
                    "model '{}' conflicts with an existing or reserved type name",
                    model.name
                ),
                Some(model.name_span),
            ));
        }
        if self.schemas.len() >= MAX_MODELS {
            return Err(Diagnostic::error(
                DiagnosticCode::UnexpectedSyntax,
                "model declaration limit exceeded",
                Some(model.name_span),
            ));
        }
        if model.fields.is_empty() || model.fields.len() > MAX_MODEL_FIELDS {
            return Err(Diagnostic::error(
                DiagnosticCode::UnexpectedSyntax,
                "invalid model field count",
                Some(model.name_span),
            ));
        }
        let mut names: Vec<&str> = Vec::with_capacity(model.fields.len());
        for field in &model.fields {
            if names.contains(&field.name.as_str()) {
                return Err(Diagnostic::error(
                    DiagnosticCode::NameConflict,
                    format!("duplicate field '{}'", field.name),
                    Some(field.name_span),
                ));
            }
            names.push(&field.name);
        }
        let id = ModelId(u16::try_from(self.schemas.len()).map_err(|_| {
            Diagnostic::error(
                DiagnosticCode::InternalError,
                "model schema index does not fit compact identity",
                Some(model.name_span),
            )
        })?);
        self.schemas.push(ModelSchema {
            id,
            name: name.into(),
            fields: Vec::new(),
        });
        Ok(id)
    }

    pub(crate) fn set_fields(
        &mut self,
        id: ModelId,
        model: &ModelDecl,
        mut resolve: impl FnMut(&FieldAnnotation) -> Result<Type, Diagnostic>,
    ) -> Result<(), Diagnostic> {
        let mut fields = Vec::with_capacity(model.fields.len());
        for field in &model.fields {
            fields.push(ModelField {
                name: field.name.clone(),
                name_span: field.name_span,
                ty: resolve(&field.annotation)?,
            });
        }
        let schema = self.schemas.get_mut(id.index()).ok_or_else(|| {
            Diagnostic::error(
                DiagnosticCode::InternalError,
                "missing reserved model schema",
                Some(model.name_span),
            )
        })?;
        schema.fields = fields;
        Ok(())
    }

    pub(crate) fn validate_composition(&self) -> Result<(), Diagnostic> {
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum State {
            Visiting,
            Done(usize),
        }
        fn referenced(ty: Type) -> Option<ModelId> {
            match ty {
                Type::Model(id)
                | Type::ModelList(id)
                | Type::OptionalModel(id)
                | Type::OptionalModelList(id) => Some(id),
                _ => None,
            }
        }
        fn visit(
            registry: &ModelRegistry,
            id: ModelId,
            states: &mut [Option<State>],
            depth: usize,
        ) -> Result<usize, Diagnostic> {
            if depth > MAX_MODEL_DEPTH {
                return Err(Diagnostic::error(
                    DiagnosticCode::UnexpectedSyntax,
                    "model composition depth limit exceeded",
                    registry
                        .get(id)
                        .and_then(|schema| schema.fields.first())
                        .map(|field| field.name_span),
                ));
            }
            match states[id.index()] {
                Some(State::Visiting) => {
                    return Err(Diagnostic::error(
                        DiagnosticCode::UnexpectedSyntax,
                        "recursive model composition is not supported",
                        registry
                            .get(id)
                            .and_then(|schema| schema.fields.first())
                            .map(|field| field.name_span),
                    ));
                }
                Some(State::Done(height)) => {
                    if depth + height - 1 > MAX_MODEL_DEPTH {
                        return Err(Diagnostic::error(
                            DiagnosticCode::UnexpectedSyntax,
                            "model composition depth limit exceeded",
                            registry
                                .get(id)
                                .and_then(|schema| schema.fields.first())
                                .map(|field| field.name_span),
                        ));
                    }
                    return Ok(depth + height - 1);
                }
                None => {}
            }
            states[id.index()] = Some(State::Visiting);
            let schema = registry.get(id).ok_or_else(|| {
                Diagnostic::error(DiagnosticCode::InternalError, "missing model schema", None)
            })?;
            let mut deepest = depth;
            for field in &schema.fields {
                if let Some(child) = referenced(field.ty) {
                    deepest = deepest.max(visit(registry, child, states, depth + 1)?);
                }
            }
            states[id.index()] = Some(State::Done(deepest - depth + 1));
            Ok(deepest)
        }
        let mut states = vec![None; self.schemas.len()];
        for schema in &self.schemas {
            visit(self, schema.id, &mut states, 1)?;
        }
        Ok(())
    }
}
