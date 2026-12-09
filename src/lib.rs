//! `require("jsonschema")`: JSON Schema validation for neoc, over the `jsonschema` crate.
//!
//! A schema is compiled once from its JSON text and checked many times. `is_valid` is the gate: it stops at the first
//! violation and builds nothing. `validate` walks the whole value and says everything that is wrong with it. A value
//! is plain data (what `simd_json` and any other plain-table decoder return, with their null); it is read where it
//! lies on the Lua stack through neoc-module's serde bridge. A live `@neoc/json` Object or Array handle is accepted
//! too, snapshotted through its `keys`/`get`/`len` methods with its nulls kept; a handle inside a plain table is not
//! (call `:to_table()` first, which drops null properties). NaN and infinity are refused. References to other documents (`$ref` to a URL or a
//! file) are not fetched.

use neoc_module::{mlua, mlua_ir};

mod value;

/// What the module is for: JSON Schema validation.
#[mlua_ir::module("jsonschema")]
mod api {
    use std::sync::Arc;

    use super::{mlua, mlua_ir, value};
    use mlua::Lua;
    use mlua_ir::{Bytes, Live, LuaError, Object, Shape};
    use serde::Serialize;

    mlua_ir::unknown_reason!(
        /// Why a value to check takes any shape.
        Data = "any plain data: tables, strings, numbers, booleans, nil and the null of a JSON decoder"
    );

    /// Why a text is not a schema.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum CompileError {
        /// The text is not JSON.
        #[error("line {line}, column {column}: {reason}")]
        Syntax {
            /// The line the parser stopped on, counting from 1.
            line: u32,
            /// The column (in bytes), counting from 1.
            column: u32,
            /// What is wrong.
            reason: String,
        },
        /// The text is JSON, but not a JSON Schema: a keyword holds the wrong thing, a pattern is not a regular
        /// expression, a reference leads nowhere.
        #[error("{reason}")]
        InvalidSchema {
            /// Where in the schema, as a JSON pointer (`/properties/name/type`); empty for the schema as a whole.
            path: String,
            /// What is wrong.
            reason: String,
        },
    }

    /// One thing wrong with a value.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Shape)]
    pub struct Violation {
        /// Where in the value, as a JSON pointer (`/users/0/name`); empty for the value as a whole.
        pub instance_path: String,
        /// The rule of the schema that was broken, as a JSON pointer (`/properties/users/items/required`).
        pub schema_path: String,
        /// The keyword of that rule (`required`, `type`, `maxLength`).
        pub keyword: String,
        /// What is wrong, for a person.
        pub reason: String,
    }

    /// Why a value does not conform to a schema.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error, LuaError)]
    #[serde(tag = "kind", rename_all = "snake_case")]
    pub enum ValidationError {
        /// The value breaks at least one rule of the schema.
        #[error("{}", value::summary(.violations))]
        Invalid {
            /// Everything that is wrong, in the order the validator found it.
            violations: Vec<Violation>,
        },
    }

    /// A compiled schema. Compile it once and keep it: checking a value against it is the fast part.
    #[derive(Clone, Object)]
    pub struct Schema {
        validator: Arc<schema::Validator>,
    }

    #[mlua_ir::object]
    impl Schema {
        /// Whether `value` conforms. Stops at the first violation and builds nothing: the gate for a handler. A
        /// value with no JSON form (a function, a buffer anywhere inside, NaN, a sparse array, text that is not
        /// UTF-8, nesting past 127 levels) raises: it is a mistake in the call, not a verdict.
        ///
        /// ```luau
        /// local schema = assert(jsonschema.compile('{"type":"integer","minimum":0}'))
        /// assert(schema:is_valid(5) and not schema:is_valid(-1) and not schema:is_valid("5"))
        /// ```
        pub fn is_valid(&self, lua: &Lua, value: Live<Data>) -> mlua::Result<bool> {
            let value = value::plain(lua, value.value, "is_valid")?;
            Ok(self.validator.is_valid(&value))
        }

        /// Check `value` against the whole schema: `true`, or everything that is wrong with it. A value with no
        /// JSON form raises, as for `is_valid`.
        ///
        /// ```luau
        /// local schema = assert(jsonschema.compile('{"type":"object","required":["name"]}'))
        /// assert(schema:validate({ name = "ada" }))
        /// local ok, err = schema:validate({ nickname = "ada" })
        /// assert(ok == nil and err ~= nil and err.violations[1].keyword == "required")
        /// ```
        pub fn validate(
            &self,
            lua: &Lua,
            value: Live<Data>,
        ) -> mlua::Result<Result<(), ValidationError>> {
            let value = value::plain(lua, value.value, "validate")?;
            let violations: Vec<Violation> = self
                .validator
                .iter_errors(&value)
                .map(|error| Violation {
                    instance_path: error.instance_path().as_str().to_owned(),
                    schema_path: error.schema_path().as_str().to_owned(),
                    keyword: error.kind().keyword().to_owned(),
                    reason: error.to_string(),
                })
                .collect();
            Ok(if violations.is_empty() {
                Ok(())
            } else {
                Err(ValidationError::Invalid { violations })
            })
        }
    }

    /// Compile a JSON Schema from its JSON text. The draft is the one its `$schema` names (2020-12 when it names
    /// none).
    ///
    /// ```luau
    /// local schema = assert(jsonschema.compile('{"type":"string","maxLength":3}'))
    /// assert(schema:is_valid("abc") and not schema:is_valid("abcd"))
    /// local _, err = jsonschema.compile('{"type":"nonsense"}')
    /// assert(err ~= nil and err.kind == "invalid_schema" and err.path == "/type")
    /// ```
    pub fn compile(schema: Bytes) -> Result<Schema, CompileError> {
        let document: serde_json::Value = serde_json::from_slice(&schema.0).map_err(|error| {
            let (line, column, reason) = value::place_and_reason(&error);
            CompileError::Syntax {
                line,
                column,
                reason,
            }
        })?;
        let validator =
            schema::validator_for(&document).map_err(|error| CompileError::InvalidSchema {
                path: error.instance_path().as_str().to_owned(),
                reason: error.to_string(),
            })?;
        Ok(Schema {
            validator: Arc::new(validator),
        })
    }
}

neoc_module::module!(jsonschema, api);

#[cfg(all(test, not(feature = "module")))]
#[path = "lib_tests.rs"]
mod tests;
