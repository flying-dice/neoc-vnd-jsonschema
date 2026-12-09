Feature: Know everything that is wrong with a value
  As a module developer
  I want every rule a value breaks, where, and why
  So that I can tell the caller how to fix a request in one round trip

  Background:
    Given the schema the user schema

  Scenario: A conforming value is true
    When I validate { name = "a", username = "u", email = "e" } against it
    Then I get the value true

  Scenario: A value that breaks a rule is refused with the reason
    When I validate { name = "alice" } against it
    Then I get nil and a message mentioning "is a required property"

  Scenario: The message is the first violation and how many more there are
    When I validate { name = 1, username = "", extra = true } against it
    Then I get nil and a message mentioning "(and 3 more)"

  Scenario: Every broken rule is listed, with its place and its keyword
    When I list where { name = 1, username = "", extra = true } breaks it
    Then I get the value { " additionalProperties", " required", "/name type", "/username minLength" }

  Scenario: A violation in a nested list says which item
    Given the schema {"properties":{"users":{"items":{"required":["name"]}}}}
    When I list where { users = { { name = "a" }, { nick = "b" } } } breaks it
    Then I get the value { "/users/1 required" }

  Scenario: A single violation is its place and its reason
    Given the schema {"properties":{"users":{"items":{"required":["name"]}}}}
    When I validate { users = { { name = "a" }, { nick = "b" } } } against it
    Then I get nil and a message mentioning "/users/1: "

  Scenario Outline: The number of violations is every rule broken, once each
    When I count the violations of <value>
    Then I get the value <count>

    Examples:
      | value                                                    | count |
      | { name = "a", username = "u", email = "e" }              | 0     |
      | { name = 1, username = "", extra = true }                | 4     |
      | {}                                                       | 3     |
