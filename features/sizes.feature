Feature: Lists of every size
  As a module developer
  I want a list of users, from one to a hundred thousand, checked against the user list schema
  So that I can trust it with a single request and a large import alike

  Scenario Outline: A list of <count> users is checked and its broken users are found
    When a list of <count> users is checked, once as it is and once with every 10th user broken
    Then the unbroken list conforms
    And the broken list is refused with <violations> violations

    Examples:
      | count  | violations |
      | 1      | 0          |
      | 10     | 4          |
      | 100    | 40         |
      | 1000   | 400        |
      | 10000  | 4000       |
      | 100000 | 40000      |
