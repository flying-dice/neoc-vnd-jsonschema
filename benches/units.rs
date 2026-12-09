//! Unit benches: instructions per call of the module's own functions, counted by callgrind (gungraun), with Luau
//! embedded. Deterministic, so a change of 1% shows. The neoc module kit runs them (`kit units`, and
//! `-- --save-baseline=NAME` / `-- --baseline=NAME` to compare).
//!
//! The inputs are bench/workloads.lua's, the ones the kit's bench times against the hand-written Luau validator. Each
//! bench builds its Lua state and input in a setup that is not counted, and returns the state, so that dropping it is
//! not counted either.

use std::hint::black_box;

use gungraun::prelude::*;
use neoc_module::mlua::prelude::*;
use neoc_module::serde::{Options, encode};

/// bench/workloads.lua, run in a Lua state.
fn workloads(lua: &Lua) -> LuaTable {
    lua.load(include_str!("../bench/workloads.lua"))
        .eval()
        .expect("workloads.lua runs")
}

/// A Lua state as neoc sets one up, and the module's table in it.
fn module() -> (Lua, LuaTable) {
    let lua = neoc_module::testing::lua();
    let exports = jsonschema::jsonschema(&lua).unwrap();
    (lua, exports)
}

/// The list of users of one of workloads.lua's `sizes`: whole, with every tenth user broken, or with the last one.
fn users(lua: &Lua, size: &str, broken: &str) -> LuaValue {
    let workloads = workloads(lua);
    let count: usize = workloads
        .get::<LuaTable>("sizes")
        .unwrap()
        .get(size)
        .unwrap();
    let is_broken: LuaValue = match broken {
        "none" => LuaValue::Nil,
        "every_tenth" => workloads.get("every_tenth").unwrap(),
        "last" => LuaValue::Function(
            workloads
                .get::<LuaFunction>("last_of")
                .unwrap()
                .call(count)
                .unwrap(),
        ),
        other => panic!("no such list: {other}"),
    };
    workloads
        .get::<LuaFunction>("users")
        .unwrap()
        .call((count, is_broken))
        .unwrap()
}

/// A compiled schema (workloads.lua's) and the list to check against it.
fn checking(size: &str, broken: &str) -> (Lua, LuaAnyUserData, LuaValue) {
    let (lua, exports) = module();
    let text: String = workloads(&lua).get("schema").unwrap();
    let schema: LuaAnyUserData = exports
        .get::<LuaFunction>("compile")
        .unwrap()
        .call(text)
        .unwrap();
    let list = users(&lua, size, broken);
    (lua, schema, list)
}

/// workloads.lua's schema text.
fn schema_text() -> String {
    workloads(&Lua::new()).get("schema").unwrap()
}

fn compiling(text: String) -> (Lua, LuaFunction, String) {
    let (lua, exports) = module();
    (lua, exports.get("compile").unwrap(), text)
}

// compile: the schema's JSON text to a compiled schema.
#[library_benchmark]
#[bench::user_list(args = (schema_text()), setup = compiling)]
fn compile((lua, compile, text): (Lua, LuaFunction, String)) -> (Lua, LuaAnyUserData) {
    let schema: LuaAnyUserData = black_box(&compile).call(black_box(text)).unwrap();
    (lua, schema)
}

// is_valid: the gate, through the module's C function. The last list has its only broken user at the end, so the check
// has to read all of it before it says no.
#[library_benchmark]
#[bench::small(args = ("small", "none"), setup = checking)]
#[bench::large(args = ("large", "none"), setup = checking)]
#[bench::large_last_broken(args = ("large", "last"), setup = checking)]
fn is_valid((lua, schema, list): (Lua, LuaAnyUserData, LuaValue)) -> (Lua, LuaAnyUserData, bool) {
    let valid: bool = black_box(&schema)
        .call_method("is_valid", black_box(list))
        .unwrap();
    (lua, schema, valid)
}

// validate: everything wrong with a list in which every tenth user breaks four rules.
#[library_benchmark]
#[bench::large_every_tenth_broken(args = ("large", "every_tenth"), setup = checking)]
fn validate(
    (lua, schema, list): (Lua, LuaAnyUserData, LuaValue),
) -> (Lua, LuaAnyUserData, LuaMultiValue) {
    let verdict: LuaMultiValue = black_box(&schema)
        .call_method("validate", black_box(list))
        .unwrap();
    (lua, schema, verdict)
}

/// The jsonschema crate alone: the compiled schema and the list as the serde_json value the module hands it.
fn crate_alone(size: &str, broken: &str) -> (schema::Validator, serde_json::Value) {
    let lua = neoc_module::testing::lua();
    let text: String = workloads(&lua).get("schema").unwrap();
    let validator =
        schema::validator_for(&serde_json::from_str(&text).expect("the schema is JSON")).unwrap();
    let list = users(&lua, size, broken);
    let value = encode(&lua, list, &Options::JSON, |slot| {
        serde_json::to_value(slot).map_err(|e| e.to_string())
    })
    .unwrap()
    .unwrap();
    (validator, value)
}

// The floor: the crate checking a ready serde_json value, with nothing to read off a Lua stack first. The distance from
// is_valid and validate to these is what the module adds: reading the value, and for validate building its violations.
#[library_benchmark]
#[bench::is_valid_large(args = ("large", "none"), setup = crate_alone)]
fn floor_is_valid(
    (validator, value): (schema::Validator, serde_json::Value),
) -> (schema::Validator, bool) {
    let valid = black_box(&validator).is_valid(black_box(&value));
    (validator, valid)
}

#[library_benchmark]
#[bench::validate_large_every_tenth_broken(args = ("large", "every_tenth"), setup = crate_alone)]
fn floor_iter_errors(
    (validator, value): (schema::Validator, serde_json::Value),
) -> (schema::Validator, usize) {
    let count = black_box(&validator).iter_errors(black_box(&value)).count();
    (validator, count)
}

library_benchmark_group!(
    name = units,
    benchmarks = [
        compile,
        is_valid,
        validate,
        floor_is_valid,
        floor_iter_errors
    ]
);
main!(library_benchmark_groups = units);
