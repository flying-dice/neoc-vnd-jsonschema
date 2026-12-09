Feature: Check a value against a compiled schema
  As a module developer handling a request
  I want to know at once whether a value conforms
  So that I can turn a bad request away before doing any work on it

  Background:
    Given the schema the user schema

  Scenario Outline: A value either conforms or it does not
    When I check <value> against it
    Then I get the value <verdict>

    Examples:
      | value                                                                | verdict |
      | { name = "alice", username = "al", email = "a@x" }                   | true    |
      | { name = "alice", username = "al", email = "a@x", phone = "123" }    | true    |
      | { name = "alice" }                                                   | false   |
      | { name = 1, username = "al", email = "a@x" }                         | false   |
      | { name = "a", username = "", email = "e" }                           | false   |
      | { name = "a", username = "u", email = "e", extra = 1 }               | false   |
      | "text"                                                               | false   |
      | nil                                                                  | false   |
      | jsonschema.null                                                      | false   |

  Scenario Outline: The values JSON Schema has types for
    Given the schema <schema>
    When I check <value> against it
    Then I get the value <verdict>

    Examples:
      | schema                                                              | value        | verdict |
      | {"type":"string"}                                                   | "hi"         | true    |
      | {"type":"string"}                                                   | 1            | false   |
      | {"type":"integer","minimum":0}                                      | 5            | true    |
      | {"type":"integer","minimum":0}                                      | -1           | false   |
      | {"type":"integer","minimum":0}                                      | 1.5          | false   |
      | {"type":"number"}                                                   | 2.5          | true    |
      | {"type":"boolean"}                                                  | false        | true    |
      | {"type":"null"}                                                     | jsonschema.null | true |
      | {"type":["string","null"]}                                          | nil          | true    |
      | {"type":"array","items":{"type":"number"},"minItems":1}             | { 1, 2.5 }   | true    |
      | {"type":"array","items":{"type":"number"},"minItems":1}             | { 1, "two" } | false   |
      | {"type":"array","items":{"type":"number"},"minItems":1}             | { a = 1 }    | false   |
      | {"type":"array","minItems":1}                                       | {}           | false   |
      | {"enum":["a","b"]}                                                  | "b"          | true    |
      | {"enum":["a","b"]}                                                  | "c"          | false   |

  Scenario: A schema is checked against again and again
    Given the schema {"type":"integer"}
    When I check 7 against it
    Then I get the value true

  Scenario Outline: Text is measured in characters, not bytes
    Given the schema {"type":"string","maxLength":3}
    When I check <value> against it
    Then I get the value <verdict>

    Examples:
      | value                  | verdict |
      | "abc"                  | true    |
      | "abcd"                 | false   |
      | "üüü"                  | true    |

  Scenario Outline: The internationalised formats are checked
    When I read the draft-07 format <format> of <value>
    Then I get the value <verdict>

    Examples:
      | format       | value                                  | verdict |
      | idn-hostname | "example.com"                          | true    |
      | idn-hostname | "über.example"                         | true    |
      | idn-hostname | "-bad-"                                | false   |
      | idn-hostname | "a..b"                                 | false   |
      | idn-email    | "user@example.com"                     | true    |
      | idn-email    | "α@παρ.gr"                             | true    |
      | idn-email    | "not an email"                         | false   |
