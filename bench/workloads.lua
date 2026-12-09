-- The inputs jsonschema is measured and specified with, defined once. Plain Lua that runs unchanged under neoc and
-- Lute (Luau): bench.lua times validating them with this module, bench.lute.luau does the same with a validator written
-- by hand in Luau, benches/units.rs counts the instructions of the same calls and sizes.feature checks lists of up to
-- 100 000 users.
local workloads = {}

-- The schema: a list of user records, as an API would take them (the user schema of the stories, in a list).
workloads.schema = [[{
    "type": "array",
    "items": {
        "type": "object",
        "required": ["name", "username", "email"],
        "properties": {
            "name":     { "type": "string", "maxLength": 255 },
            "username": { "type": "string", "minLength": 1, "maxLength": 64 },
            "email":    { "type": "string", "maxLength": 255 },
            "phone":    { "type": "string" }
        },
        "additionalProperties": false
    }
}]]

-- A list of `count` users. `is_broken(i)` marks the users that break four rules of the schema: a name that is not
-- text, a username that is empty, no email and a member the schema does not allow.
function workloads.users(count, is_broken)
    local users = {}
    for i = 1, count do
        if is_broken and is_broken(i) then
            users[i] = { name = i, username = "", extra = true }
        elseif i % 2 == 0 then
            users[i] = { name = "User " .. i, username = "user" .. i, email = "user" .. i .. "@example.com", phone = "+44 20 7946 " .. i }
        else
            users[i] = { name = "User " .. i, username = "user" .. i, email = "user" .. i .. "@example.com" }
        end
    end
    return users
end

-- The lists the benches time: small enough that the cost of a call shows, large enough that the cost per value does.
workloads.sizes = { small = 16, large = 2000 }

-- Every tenth user broken: what a bad import looks like.
function workloads.every_tenth(i)
    return i % 10 == 0
end

-- Only the last user broken: the worst case for a check that stops at the first violation.
function workloads.last_of(count)
    return function(i)
        return i == count
    end
end

return workloads
