//! The executable spec: the Gherkin features in `features/`, plus the standard ones neoc-module-spec ships (require,
//! types, performance), run against the built module as a black box by the neoc module kit (`neoc-kit spec`).
//!
//! A schema is given as text, and each scenario compiles it inside the script it runs; what a call returns is
//! compared in Luau by the shared steps.

use cucumber::{given, then, when};
use neoc_module_spec::{Spec, luau_text, run_script};

/// The schema most stories check against: a user record, as an API would take it.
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

/// Named inputs a table cell cannot spell, beyond the ones every module has (`neoc_module_spec::fixture`).
fn fixture(name: &str) -> Option<String> {
    match name {
        "a function" => Some("print".into()),
        "a buffer" => Some("buffer.create(2)".into()),
        "a table holding a buffer" => Some("{ data = buffer.create(2) }".into()),
        "NaN" => Some("0 / 0".into()),
        "a sparse array" => Some("{ [1] = 1, [3] = 3 }".into()),
        _ => neoc_module_spec::fixture(name),
    }
}

/// The Luau for a value a step names: a fixture, or the expression itself.
fn value(text: &str) -> String {
    fixture(text).unwrap_or_else(|| text.to_owned())
}

/// The Luau text of a schema a step names: the user schema, or the schema's own text.
fn schema_text(text: &str) -> String {
    match text {
        "the user schema" => luau_text(USER_SCHEMA),
        other => fixture(other).unwrap_or_else(|| luau_text(other)),
    }
}

/// The schema of the scenario, as Luau text.
#[derive(Default)]
struct Subject(String);

/// Luau that compiles the scenario's schema, as `schema`, and runs `then`.
fn with_schema(world: &mut Spec, then: &str) -> String {
    let text = world.state::<Subject>().0.clone();
    format!("(function() local schema = assert(jsonschema.compile({text})) {then} end)()")
}

// ---------------------------------------------------------------- compiling

#[when(regex = r"^I read the error (kind|line|path) of compiling (.+)$")]
fn compile_error(world: &mut Spec, field: String, text: String) {
    world.call = Some(format!(
        "(function() local _, err = jsonschema.compile({}) return err and err.{field} end)()",
        schema_text(&text)
    ));
}

#[when(regex = r"^I compile (.+)$")]
fn compile(world: &mut Spec, text: String) {
    world.call = Some(format!("jsonschema.compile({})", schema_text(&text)));
}

#[then(regex = r"^I get a schema$")]
fn a_schema(world: &mut Spec) {
    let outcome = world
        .outcome(r#"print(if string.find(tostring(value), "^jsonschema_Schema") then "schema" else tostring(value))"#);
    assert_eq!(
        outcome.kind, "schema",
        "expected a schema, got {}: {}",
        outcome.kind, outcome.detail
    );
}

// ---------------------------------------------------------------- checking

#[given(regex = r"^the schema (.+)$")]
fn the_schema(world: &mut Spec, text: String) {
    world.state::<Subject>().0 = schema_text(&text);
}

#[when(regex = r"^I check (.+) against it$")]
fn is_valid(world: &mut Spec, input: String) {
    world.call = Some(with_schema(
        world,
        &format!("return schema:is_valid({})", value(&input)),
    ));
}

#[when(regex = r"^I validate (.+) against it$")]
fn validate(world: &mut Spec, input: String) {
    world.call = Some(with_schema(
        world,
        &format!("return schema:validate({})", value(&input)),
    ));
}

#[when(regex = r"^I list where (.+) breaks it$")]
fn list_violations(world: &mut Spec, input: String) {
    let then = format!(
        "local ok, err = schema:validate({}) \
         if ok then return {{}} end \
         local places = {{}} \
         for _, violation in err.violations do table.insert(places, violation.instance_path .. ' ' .. violation.keyword) end \
         table.sort(places) return places",
        value(&input)
    );
    world.call = Some(with_schema(world, &then));
}

#[when(regex = r"^I count the violations of (.+)$")]
fn count_violations(world: &mut Spec, input: String) {
    let then = format!(
        "local _, err = schema:validate({}) return if err then #err.violations else 0",
        value(&input)
    );
    world.call = Some(with_schema(world, &then));
}

#[when(regex = r"^I read the draft-07 format (\S+) of (.+)$")]
fn format_check(world: &mut Spec, format: String, input: String) {
    world.call = Some(format!(
        "(function() local schema = assert(jsonschema.compile('{{\"$schema\":\"http://json-schema.org/draft-07/schema#\",\"type\":\"string\",\"format\":\"{format}\"}}')) \
         return schema:is_valid({}) end)()",
        value(&input)
    ));
}

// ---------------------------------------------------------------- lists of every size

/// bench/workloads.lua: the lists the benches time, built here at any size.
const WORKLOADS: &str = include_str!("../bench/workloads.lua");

/// What a list of users came to: whether the conforming list conformed, and the violations of the broken one.
#[derive(Default)]
struct Listed {
    conforming: String,
    violations: String,
}

#[when(
    regex = r"^a list of (\d+) users is checked, once as it is and once with every 10th user broken$"
)]
fn users_checked(world: &mut Spec, count: usize) {
    let script = format!(
        "local workloads = (function()\n{WORKLOADS}\nend)()\n\
         local jsonschema = require(\"jsonschema\")\n\
         local schema = assert(jsonschema.compile(workloads.schema))\n\
         local good = workloads.users({count}, nil)\n\
         local broken = workloads.users({count}, function(i) return i % 10 == 0 end)\n\
         local ok, err = schema:validate(good)\n\
         print(\"conforming\\t\" .. tostring(ok == true and schema:is_valid(good)))\n\
         local bad, why = schema:validate(broken)\n\
         local count = if bad == true then 0 else #why.violations\n\
         print(\"violations\\t\" .. count .. \" \" .. tostring(schema:is_valid(broken) == (count == 0)))\n"
    );
    let output = run_script(&script);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 output");
    let line = |prefix: &str| {
        stdout
            .lines()
            .find_map(|l| l.strip_prefix(prefix))
            .unwrap_or_else(|| panic!("no {prefix} line in {stdout}"))
            .to_owned()
    };
    *world.state() = Listed {
        conforming: line("conforming\t"),
        violations: line("violations\t"),
    };
}

#[then(regex = r"^the unbroken list conforms$")]
fn unbroken_conforms(world: &mut Spec) {
    assert_eq!(world.state::<Listed>().conforming, "true");
}

#[then(regex = r"^the broken list is refused with (\d+) violations$")]
fn broken_refused(world: &mut Spec, violations: usize) {
    assert_eq!(
        world.state::<Listed>().violations,
        format!("{violations} true")
    );
}

fn main() {
    neoc_module_spec::run(env!("CARGO_MANIFEST_DIR"));
}
