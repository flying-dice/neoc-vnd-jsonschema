Feature: A value that cannot be JSON is a mistake in the call
  As a module developer
  I want a value JSON has no form for refused loudly, not judged as invalid
  So that a bug in my code is never mistaken for a bad request

  Background:
    Given the schema {"type":"object"}

  Scenario Outline: A value with no JSON form raises, from either method
    When I <method> <value> against it
    Then the call raises "argument #1 'value'"

    Examples:
      | method   | value                      |
      | check    | a function                 |
      | check    | a buffer                   |
      | check    | a table holding a buffer   |
      | check    | NaN                        |
      | check    | a sparse array             |
      | check    | a string that is not UTF-8 |
      | validate | a function                 |
      | validate | a table holding a buffer   |
      | validate | NaN                        |

  Scenario: What is wrong is said
    When I check a table holding a buffer against it
    Then the call raises "buffer"

  Scenario: Passing something other than schema text to compile is a programming error
    When I call jsonschema.compile(42)
    Then the call raises "compile"

  Scenario: Passing a table to compile is a programming error
    When I call jsonschema.compile({ type = "string" })
    Then the call raises "compile"
