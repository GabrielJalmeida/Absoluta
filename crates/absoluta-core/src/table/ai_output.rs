//! Append only the validated, owned classification fields to an immutable table.

use super::{
    Column, DataError, ErrorKind, MAX_CELLS, MAX_FIELD_BYTES, MAX_ROWS, Schema, Table,
    forbidden_control,
};
use crate::ScalarType;

impl Table {
    pub(crate) fn append_ai_columns(
        &self,
        schema: Schema,
        rows: Vec<[String; 3]>,
    ) -> Result<Self, DataError> {
        let original_width = self.schema.columns().len();
        let width = schema.columns().len();
        if width != original_width + 3
            || &schema.columns()[..original_width] != self.schema.columns()
            || schema.columns()[original_width..]
                .iter()
                .any(|c| c.kind != ScalarType::Text)
            || rows.len() != self.len()
        {
            return Err(DataError::new(ErrorKind::CodecDisagreement));
        }
        if rows.len() > MAX_ROWS || rows.len().saturating_mul(width) > MAX_CELLS {
            return Err(DataError::new(ErrorKind::CellLimit));
        }
        for row in &rows {
            for value in row {
                if value.len() > MAX_FIELD_BYTES {
                    return Err(DataError::new(ErrorKind::FieldLimit));
                }
                if value.chars().any(forbidden_control) {
                    return Err(DataError::new(ErrorKind::InvalidControl));
                }
            }
        }

        let mut output = Self::empty(schema, self.len());
        for (src, dst) in self.columns.iter().zip(&mut output.columns) {
            for row in 0..self.len() {
                dst.push(
                    src.get(row)
                        .ok_or_else(|| DataError::new(ErrorKind::CodecDisagreement))?,
                )?;
            }
        }
        for row in rows {
            for (dst, value) in output.columns[original_width..].iter_mut().zip(row) {
                let Column::Text(values) = dst else {
                    return Err(DataError::new(ErrorKind::CodecDisagreement));
                };
                values.push(value);
            }
        }
        output.origins.extend_from_slice(&self.origins);
        Ok(output)
    }
}
