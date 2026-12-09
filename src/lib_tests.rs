//! Unit tests of the API in lib.rs and value.rs, run with Luau embedded (`cargo test --lib --no-default-features`);
//! kept out of lib.rs so that coverage measures the module, not its tests. They are the legacy `vnd:jsonschema`
//! crate's unit tests, ported to the native module. `neoc_module::module!` adds the declarations and doc-example tests.

use neoc_module::mlua::prelude::*;

use crate::api::Violation;
use crate::value::{place_and_reason, summary};

const USER_SCHEMA: &str = r#"{
    "type": "object",
    "required": ["name", "username", "email"],
    "properties": {
        "name":     { "type": "string", "maxLength": 255 },
        "username": { "type": "string", "minLength": 1, "maxLength": 64 },
        "email":    { "type": "string", "maxLength": 255 },
        "phone":    { "type": "string" }
    },
    "additionalProperties": false
}"#;

/// Runs Luau with the module as `jsonschema` and the user schema's text as `USER_SCHEMA`.
fn eval<T: FromLuaMulti>(code: &str) -> T {
    let lua = neoc_module::testing::lua();
    lua.globals()
        .set("jsonschema", crate::jsonschema(&lua).unwrap())
        .unwrap();
    lua.globals().set("USER_SCHEMA", USER_SCHEMA).unwrap();
    lua.load(code).eval().unwrap()
}

fn violation(instance_path: &str, reason: &str) -> Violation {
    Violation {
        instance_path: instance_path.to_owned(),
        schema_path: String::new(),
        keyword: String::new(),
        reason: reason.to_owned(),
    }
}

#[test]
fn a_summary_is_the_first_violation_and_a_count() {
    assert_eq!(summary(&[]), "the value does not conform to the schema");
    assert_eq!(
        summary(&[violation("", "5 is not a string")]),
        "the value: 5 is not a string"
    );
    assert_eq!(
        summary(&[
            violation("/a/0", "too long"),
            violation("", "x"),
            violation("", "y")
        ]),
        "/a/0: too long (and 2 more)"
    );
}

#[test]
fn a_parse_error_is_a_place_and_a_reason() {
    let error = serde_json::from_str::<serde_json::Value>("{\n not json").unwrap_err();
    let (line, column, reason) = place_and_reason(&error);
    assert_eq!((line, column), (2, 2));
    assert!(!reason.contains(" at line "), "{reason}");
    // an error with no position (serde's own, as a data error is not) keeps its whole text
    let positionless: serde_json::Error = serde::de::Error::custom("boom");
    assert_eq!(place_and_reason(&positionless), (0, 0, "boom".to_owned()));
}

#[test]
fn compile_refuses_what_is_not_a_schema() {
    let (syntax_line, syntax_text, path, reason, text): (u32, String, String, String, String) =
        eval(
            r#"
        assert(jsonschema.compile(USER_SCHEMA))
        local none, syntax = jsonschema.compile("{\n not json")
        assert(none == nil and syntax.kind == "syntax" and syntax.column >= 1 and syntax.op == "jsonschema.compile")
        local also, invalid = jsonschema.compile('{"properties":{"name":{"type":"nonsense"}}}')
        assert(also == nil and invalid.kind == "invalid_schema")
        local _, pattern = jsonschema.compile('{"pattern":"("}')
        assert(pattern.kind == "invalid_schema")
        return syntax.line, tostring(syntax), invalid.path, invalid.reason, tostring(invalid)
        "#,
        );
    assert_eq!(syntax_line, 2);
    assert!(
        syntax_text.starts_with("jsonschema.compile: syntax: line 2, column "),
        "got: {syntax_text}"
    );
    assert_eq!(path, "/properties/name/type");
    assert!(reason.contains("nonsense"), "got: {reason}");
    assert_eq!(
        text,
        format!("jsonschema.compile: invalid_schema: {reason}")
    );
}

#[test]
fn is_valid_is_the_gate() {
    let seen: Vec<bool> = eval(
        r#"
        local s = assert(jsonschema.compile(USER_SCHEMA))
        return {
            s:is_valid({ name = "alice", username = "al", email = "a@x" }),
            s:is_valid({ name = "alice" }),
            s:is_valid({ name = 1, username = "al", email = "a@x" }),
            s:is_valid({ name = "a", username = "u", email = "e", extra = 1 }),
            s:is_valid("text"),
            s:is_valid(nil),
        }
        "#,
    );
    assert_eq!(seen, [true, false, false, false, false, false]);
}

#[test]
fn validate_says_everything_that_is_wrong() {
    let (count, keywords, places, rules, message, text): (
        u32,
        Vec<String>,
        Vec<String>,
        Vec<String>,
        String,
        String,
    ) = eval(
        r#"
        local s = assert(jsonschema.compile(USER_SCHEMA))
        local ok, none = s:validate({ name = "a", username = "u", email = "e" })
        assert(ok == true and none == nil)
        local bad, err = s:validate({ name = 1, username = "", extra = true })
        assert(bad == nil and err.kind == "invalid" and err.op == "jsonschema.Schema:validate")
        local keywords, places, rules = {}, {}, {}
        for _, violation in err.violations do
            assert(type(violation.reason) == "string" and violation.reason ~= "")
            table.insert(keywords, violation.keyword)
            table.insert(places, violation.instance_path)
            table.insert(rules, violation.schema_path)
        end
        table.sort(keywords)
        table.sort(places)
        table.sort(rules)
        return #err.violations, keywords, places, rules, err.message, tostring(err)
        "#,
    );
    assert_eq!(count, 4);
    assert_eq!(
        keywords,
        ["additionalProperties", "minLength", "required", "type"]
    );
    assert_eq!(places, ["", "", "/name", "/username"]);
    assert_eq!(
        rules,
        [
            "/additionalProperties",
            "/properties/name/type",
            "/properties/username/minLength",
            "/required"
        ]
    );
    assert!(message.ends_with("(and 3 more)"), "got: {message}");
    assert_eq!(
        text,
        format!("jsonschema.Schema:validate: invalid: {message}")
    );
}

#[test]
fn a_single_violation_is_its_place_and_reason() {
    let (message, path): (String, String) = eval(
        r#"
        local s = assert(jsonschema.compile('{"properties":{"users":{"items":{"required":["name"]}}}}'))
        local _, err = s:validate({ users = { { name = "a" }, { nick = "b" } } })
        assert(#err.violations == 1)
        return err.message, err.violations[1].instance_path
        "#,
    );
    assert_eq!(path, "/users/1");
    assert!(
        message.starts_with("/users/1: ") && message.contains("\"name\" is a required property"),
        "{message}"
    );
}

#[test]
fn primitives_are_validated() {
    let seen: Vec<bool> = eval(
        r#"
        local text = assert(jsonschema.compile('{"type":"string"}'))
        local whole = assert(jsonschema.compile('{"type":"integer","minimum":0}'))
        local list = assert(jsonschema.compile('{"type":"array","items":{"type":"number"},"minItems":1}'))
        return {
            text:is_valid("hi"), text:is_valid(1),
            whole:is_valid(5), whole:is_valid(-1), whole:is_valid(1.5),
            list:is_valid({ 1, 2.5 }), list:is_valid({ 1, "two" }), list:is_valid({ a = 1 }),
        }
        "#,
    );
    assert_eq!(seen, [true, false, true, false, false, true, false, false]);
}

/// The value a decoder returns is plain data: its null (the null light userdata) is JSON null, an empty array is `[]`.
#[test]
fn a_decoders_nulls_and_empty_arrays_are_validated_as_what_they_are() {
    let lua = neoc_module::testing::lua();
    lua.globals()
        .set("jsonschema", crate::jsonschema(&lua).unwrap())
        .unwrap();
    lua.globals().set("null", LuaValue::NULL).unwrap();
    let seen: Vec<bool> = lua
        .load(
            r#"
            local nullable = assert(jsonschema.compile('{"type":["string","null"]}'))
            local only_null = assert(jsonschema.compile('{"type":"null"}'))
            local record = assert(jsonschema.compile('{"properties":{"port":{"type":"null"}},"required":["port"]}'))
            return {
                nullable:is_valid(null), nullable:is_valid(nil), nullable:is_valid("a"), nullable:is_valid(1),
                only_null:is_valid(null), only_null:is_valid(false),
                record:is_valid({ port = null }), record:is_valid({}),
            }
            "#,
        )
        .eval()
        .unwrap();
    assert_eq!(seen, [true, true, true, false, true, false, true, false]);
}

/// `idn-hostname` and `idn-email` need jsonschema's `idna` feature; without it every value passes, so both the valid
/// and the invalid side are pinned.
/// A stand-in for `@neoc/json` v0.3.0's handles: its type names and its `keys`/`get`/`len` methods, where a JSON null
/// is `nil`. The real handles are the host's; this only pins what the module asks of them.
struct Handle<const ARRAY: bool>(serde_json::Value);

impl<const ARRAY: bool> LuaUserData for Handle<ARRAY> {
    fn add_fields<F: LuaUserDataFields<Self>>(fields: &mut F) {
        fields.add_meta_field(
            "__type",
            if ARRAY {
                "neoc_json_Array"
            } else {
                "neoc_json_Object"
            },
        );
    }
    fn add_methods<M: LuaUserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("keys", |_, this, ()| {
            Ok(this
                .0
                .as_object()
                .map(|o| o.keys().cloned().collect::<Vec<_>>())
                .unwrap_or_default())
        });
        methods.add_method("len", |_, this, ()| {
            Ok(this.0.as_array().map_or(0, Vec::len))
        });
        methods.add_method("get", |lua, this, key: LuaValue| {
            let found = match &key {
                LuaValue::Integer(i) => this.0.get(usize::try_from(*i).unwrap() - 1),
                LuaValue::String(k) => this.0.get(&*k.to_str()?),
                _ => None,
            };
            match found {
                None | Some(serde_json::Value::Null) => Ok(LuaValue::Nil),
                Some(serde_json::Value::String(s)) => Ok(LuaValue::String(lua.create_string(s)?)),
                Some(serde_json::Value::Number(n)) => Ok(LuaValue::Number(n.as_f64().unwrap())),
                Some(serde_json::Value::Bool(b)) => Ok(LuaValue::Boolean(*b)),
                Some(nested @ serde_json::Value::Array(_)) => lua
                    .create_userdata(Handle::<true>(nested.clone()))
                    .map(LuaValue::UserData),
                Some(nested) => lua
                    .create_userdata(Handle::<false>(nested.clone()))
                    .map(LuaValue::UserData),
            }
        });
    }
}

/// A live `@neoc/json` Object or Array is read through its methods, so its JSON nulls (nil for an existing key or
/// index) stay null; a handle inside a plain table is still refused as userdata.
#[test]
fn a_json_handle_keeps_its_nulls() {
    let lua = neoc_module::testing::lua();
    lua.globals()
        .set("jsonschema", crate::jsonschema(&lua).unwrap())
        .unwrap();
    let object = serde_json::json!({ "a": null, "b": [1, null], "c": { "d": null }, "e": "x" });
    lua.globals()
        .set(
            "object",
            lua.create_userdata(Handle::<false>(object)).unwrap(),
        )
        .unwrap();
    let array = serde_json::json!([1, null, { "n": null }]);
    lua.globals()
        .set("array", lua.create_userdata(Handle::<true>(array)).unwrap())
        .unwrap();
    let results: Vec<bool> = lua
        .load(
            r#"
            local record = assert(jsonschema.compile([[{"type":"object","required":["a","b","c","e"],
                "properties":{"a":{"type":"null"},
                    "b":{"type":"array","prefixItems":[{"type":"integer"},{"type":"null"}],"items":false},
                    "c":{"type":"object","required":["d"],"properties":{"d":{"type":"null"}}},"e":{"type":"string"}},
                "additionalProperties":false}]]))
            local list = assert(jsonschema.compile([[{"type":"array","minItems":3,"maxItems":3,
                "prefixItems":[{"type":"integer"},{"type":"null"},{"required":["n"],"properties":{"n":{"type":"null"}}}]}]]))
            return { record:is_valid(object), record:validate(object) == true, list:is_valid(array),
                     not list:is_valid({ 1, 2, 3 }), not pcall(list.is_valid, list, { object }) }
            "#,
        )
        .eval()
        .unwrap();
    assert_eq!(results, [true; 5]);
}

#[test]
fn idn_formats_are_checked() {
    let (hostname, email, keyword): (Vec<bool>, Vec<bool>, String) = eval(
        r#"
        local function format_schema(format)
            return assert(jsonschema.compile(
                '{"$schema":"http://json-schema.org/draft-07/schema#","type":"string","format":"' .. format .. '"}'
            ))
        end
        local hostname, email = format_schema("idn-hostname"), format_schema("idn-email")
        local _, err = hostname:validate("-bad-")
        assert(err.violations[1].reason:find("idn-hostname", 1, true))
        return {
            hostname:is_valid("example.com"), hostname:is_valid("\195\188ber.example"),
            hostname:is_valid("-bad-"), hostname:is_valid("a..b"), hostname:is_valid("xn--"),
            hostname:is_valid(string.rep("a", 64) .. ".com"),
        }, {
            email:is_valid("user@example.com"), email:is_valid("\206\177@\207\128\206\177\207\129.gr"),
            email:is_valid("not an email"), email:is_valid("@nope"),
        }, err.violations[1].keyword
        "#,
    );
    assert_eq!(hostname, [true, true, false, false, false, false]);
    assert_eq!(email, [true, true, false, false]);
    assert_eq!(keyword, "format");
}

/// A value with no JSON form is refused by both methods; a buffer is never validated as an array of numbers.
#[test]
fn what_is_not_plain_data_is_refused_as_an_argument() {
    let refused: Vec<String> = eval(
        r#"
        local s = assert(jsonschema.compile('{"type":"object"}'))
        local deep = { buffer.create(2) }
        for _ = 2, 100 do
            deep = { inner = deep }
        end
        local self_holding = {}
        self_holding.me = self_holding
        local out = {}
        for _, value in { print, { f = print }, buffer.create(2), { data = buffer.create(2) }, deep, self_holding,
                          0 / 0, { [1] = 1, [3] = 3 }, "\255" } do
            for _, method in { "is_valid", "validate" } do
                local ok, err = pcall(s[method], s, value)
                assert(not ok)
                assert(tostring(err):find("jsonschema.Schema:" .. method .. ": argument #1 'value'", 1, true), tostring(err))
                table.insert(out, tostring(err))
            end
        end
        assert(not pcall(jsonschema.compile, 42) and not pcall(jsonschema.compile, { type = "string" }))
        return out
        "#,
    );
    assert_eq!(refused.len(), 18);
}

#[test]
fn a_reference_to_another_document_is_not_fetched() {
    let kind: String = eval(
        r#"
        local schema, err = jsonschema.compile('{"$ref":"https://example.invalid/schema.json"}')
        assert(schema == nil)
        return err.kind
        "#,
    );
    assert_eq!(kind, "invalid_schema");
}

/// A schema is compiled once and checked many times, from any number of places: copies share the validator.
#[test]
fn a_compiled_schema_is_checked_again_and_again() {
    let seen: Vec<bool> = eval(
        r#"
        local s = assert(jsonschema.compile('{"type":"integer"}'))
        local out = {}
        for i = 1, 5 do table.insert(out, s:is_valid(i) and not s:is_valid(i + 0.5)) end
        return out
        "#,
    );
    assert_eq!(seen, [true; 5]);
}
