Feature: Compile a JSON Schema
  As a module developer
  I want to compile a schema from its JSON text once
  So that I can check many values against it, and learn at once when the schema itself is wrong

  Scenario: A schema compiles
    When I compile the user schema
    Then I get a schema

  Scenario Outline: Any draft a schema names compiles
    When I compile {"$schema":"<draft>","type":"string"}
    Then I get a schema

    Examples:
      | draft                                          |
      | http://json-schema.org/draft-04/schema#        |
      | http://json-schema.org/draft-06/schema#        |
      | http://json-schema.org/draft-07/schema#        |
      | https://json-schema.org/draft/2019-09/schema   |
      | https://json-schema.org/draft/2020-12/schema   |

  Scenario: A boolean schema compiles
    When I compile true
    Then I get a schema

  Scenario: Text that is not JSON is a syntax error with its place
    When I compile {"type":
    Then I get nil and a message mentioning "line 1, column"

  Scenario Outline: A syntax error says what it is and where
    When I read the error <field> of compiling <text>
    Then I get the value <value>

    Examples:
      | text                 | field | value    |
      | {"type":             | kind  | "syntax" |
      | {"type":             | line  | 1        |
      | not json             | kind  | "syntax" |
      | empty text           | kind  | "syntax" |

  Scenario Outline: JSON that is not a schema is refused where it is wrong
    When I read the error <field> of compiling <text>
    Then I get the value <value>

    Examples:
      | text                                        | field | value                      |
      | {"type":"nonsense"}                         | kind  | "invalid_schema"           |
      | {"type":"nonsense"}                         | path  | "/type"                    |
      | {"properties":{"name":{"type":"nonsense"}}} | path  | "/properties/name/type"    |
      | {"pattern":"("}                             | kind  | "invalid_schema"           |
      | {"minLength":"three"}                       | path  | "/minLength"               |
      | 42                                          | kind  | "invalid_schema"           |

  Scenario: A reference to another document is not fetched
    When I read the error kind of compiling {"$ref":"https://example.invalid/schema.json"}
    Then I get the value "invalid_schema"

  Scenario: A reference within the schema is resolved
    Given the schema {"$defs":{"id":{"type":"integer"}},"properties":{"a":{"$ref":"#/$defs/id"}}}
    When I check { a = 1 } against it
    Then I get the value true
