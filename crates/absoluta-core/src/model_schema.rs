//! Program-local model declarations. Schemas are not runtime types or effects.

use crate::{Diagnostic, DiagnosticCode, ModelDecl, ScalarType, Type};

pub const MAX_MODELS: usize = 256;
pub const MAX_MODEL_FIELDS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelId(u16);

impl ModelId {
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ModelField {
    name: String,
    ty: Type,
}

impl ModelField {
    pub fn name(&self) -> &str {
        &self.name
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

    pub(crate) fn register(&mut self, model: &ModelDecl) -> Result<(), Diagnostic> {
        self.register_named(model, &model.name).map(|_| ())
    }

    pub(crate) fn register_named(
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
        let mut fields: Vec<ModelField> = Vec::with_capacity(model.fields.len());
        for field in &model.fields {
            if fields.iter().any(|existing| existing.name == field.name) {
                return Err(Diagnostic::error(
                    DiagnosticCode::NameConflict,
                    format!("duplicate field '{}'", field.name),
                    Some(field.name_span),
                ));
            }
            fields.push(ModelField {
                name: field.name.clone(),
                // Unlike a legacy variable binding, a model field has exactly one type.
                ty: match &field.annotation {
                    crate::syntax::TypeAnnotation::Scalar(ty) => Type::from_scalar(*ty),
                    crate::syntax::TypeAnnotation::List(ty) => Type::List(*ty),
                    crate::syntax::TypeAnnotation::Named { .. } => {
                        return Err(Diagnostic::error(
                            DiagnosticCode::UnsupportedFeature,
                            "nested model fields are not yet supported",
                            Some(field.name_span),
                        ));
                    }
                },
            });
        }
        let id = ModelId(u16::try_from(self.schemas.len()).map_err(|_| {
            Diagnostic::error(
                DiagnosticCode::UnexpectedSyntax,
                "model declaration limit exceeded",
                Some(model.name_span),
            )
        })?);
        self.schemas.push(ModelSchema {
            id,
            name: name.into(),
            fields,
        });
        Ok(id)
    }
}
