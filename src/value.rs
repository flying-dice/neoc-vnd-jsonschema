//! What the API in lib.rs leans on: a script's value as plain data, the one-line summary of violations, and a JSON
//! parse error as a place and a reason. Kept out of the `#[mlua_ir::module]`, whose items become the Lua API.

use neoc_module::serde::{Options, encode};
use neoc_module::{MAX_DEPTH, mlua};

use crate::api::Violation;

/// A script's value as JSON, read where it lies on the Lua stack. A value with no JSON form (a function, thread,
/// buffer, vector or userdata, NaN or infinity, a sparse array, a key that is not a string or number, text that is
/// not UTF-8, nesting past 127 levels, a table that contains itself) raises `Schema:<method>: argument #1 'value'`.
///
/// The one userdata read is a live `@neoc/json` Object or Array handle (recognised by its `typeof` name), snapshotted
/// through its own Lua methods so that its JSON nulls survive; a handle nested in another handle is read the same
/// way, but one inside a plain table is refused like any userdata. Numbers arrive through the handle's `get` as f64,
/// so an integer beyond 2^53 is rounded before it is validated.
pub fn plain(lua: &mlua::Lua, value: mlua::Value, method: &str) -> mlua::Result<serde_json::Value> {
    read(lua, value, 0).map_err(|reason| {
        mlua::Error::runtime(format!(
            "jsonschema.Schema:{method}: argument #1 'value': {reason}"
        ))
    })
}

/// `@neoc/json` v0.3.0's userdata type names (what `typeof` says of its handles).
const OBJECT: &str = "neoc_json_Object";
const ARRAY: &str = "neoc_json_Array";

/// `OBJECT` or `ARRAY` when Luau's `typeof(value)` says so, `None` for anything else (or when `typeof` is missing).
///
/// Read through `typeof`, not `AnyUserData::type_name`: that one consults this library's own copy of mlua, which has
/// never registered a userdata type the host (neoc) created, so it errors on exactly the handles wanted here. The name
/// is a label, not proof of origin: any userdata that claims it and has the methods is read the same way.
fn handle_kind(lua: &mlua::Lua, value: &mlua::Value) -> Option<&'static str> {
    let typeof_fn: mlua::Function = lua.globals().get("typeof").ok()?;
    let name: mlua::LuaString = typeof_fn.call(value.clone()).ok()?;
    match &*name.to_str().ok()? {
        OBJECT => Some(OBJECT),
        ARRAY => Some(ARRAY),
        _ => None,
    }
}

/// `value` at `depth` levels of handles: a handle by its `keys`/`get` or `len`/`get` methods (nil is JSON null),
/// anything else by the serde bridge, left the depth the handles have not used.
fn read(lua: &mlua::Lua, value: mlua::Value, depth: usize) -> Result<serde_json::Value, String> {
    use mlua::ObjectLike;
    if let mlua::Value::UserData(handle) = &value
        && let Some(kind) = handle_kind(lua, &value)
    {
        if depth >= MAX_DEPTH {
            return Err(format!("value nests deeper than {MAX_DEPTH} levels"));
        }
        let lua_error = |error: mlua::Error| error.to_string();
        let child = |key: mlua::Value| {
            let element: mlua::Value = handle.call_method("get", key).map_err(lua_error)?;
            read(lua, element, depth + 1)
        };
        return if kind == OBJECT {
            let keys: Vec<String> = handle.call_method("keys", ()).map_err(lua_error)?;
            let mut map = serde_json::Map::with_capacity(keys.len());
            for key in keys {
                let element = child(mlua::Value::String(
                    lua.create_string(&key).map_err(lua_error)?,
                ))?;
                map.insert(key, element);
            }
            Ok(serde_json::Value::Object(map))
        } else {
            let len: usize = handle.call_method("len", ()).map_err(lua_error)?;
            (1..=len)
                .map(|i| child(mlua::Value::Integer(i as mlua::Integer)))
                .collect::<Result<_, _>>()
                .map(serde_json::Value::Array)
        };
    }
    let options = Options {
        max_depth: MAX_DEPTH - depth,
        ..Options::JSON
    };
    encode(lua, value, &options, |slot| {
        serde_json::to_value(slot).map_err(|error| error.to_string())
    })
    .map_err(|error| error.to_string())?
}

/// One line for a list of violations: the first, and how many more.
pub fn summary(violations: &[Violation]) -> String {
    let Some(first) = violations.first() else {
        return "the value does not conform to the schema".to_owned();
    };
    let place = if first.instance_path.is_empty() {
        "the value"
    } else {
        first.instance_path.as_str()
    };
    match violations.len() - 1 {
        0 => format!("{place}: {}", first.reason),
        more => format!("{place}: {} (and {more} more)", first.reason),
    }
}

/// Where serde_json stopped (line and column, from 1) and why, without the position serde_json appends to its message.
pub fn place_and_reason(error: &serde_json::Error) -> (u32, u32, String) {
    let wide = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let text = error.to_string();
    let reason = match text.rfind(" at line ") {
        Some(end) => text[..end].to_owned(),
        None => text,
    };
    (wide(error.line()), wide(error.column()), reason)
}
