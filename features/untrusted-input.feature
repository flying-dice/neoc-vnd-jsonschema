Feature: Refuse hostile input safely
  As a module developer handling input I do not control
  I want data that would exhaust the stack refused with a message, and a schema that cannot hang the compile
  So that a hostile request cannot take my service down

  Background:
    Given the schema {"type":"object"}

  Scenario: Data nested past 127 levels is refused
    When I check data nested 200 levels deep against it
    Then the call raises "nests"

  Scenario: A table that contains itself is refused
    When I check a table that contains itself against it
    Then the call raises "nests"

  Scenario: Data nested 100 levels deep is checked
    When I check data nested 100 levels deep against it
    Then I get the value true

  Scenario: A pattern that is not a regular expression is refused when the schema is compiled
    When I read the error kind of compiling {"pattern":"("}
    Then I get the value "invalid_schema"

  Scenario Outline: A schema whose references loop back on themselves is checked, not followed forever
    Given the schema <schema>
    When I check { a = { a = 1 } } against it
    Then I get the value true

    Examples:
      | schema                                                                                |
      | {"$ref":"#"}                                                                          |
      | {"properties":{"a":{"$ref":"#"}}}                                                     |
      | {"$defs":{"a":{"$ref":"#/$defs/b"},"b":{"$ref":"#/$defs/a"}},"$ref":"#/$defs/a"}      |
