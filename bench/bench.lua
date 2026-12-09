-- jsonschema's operations for the kit's bench: this module under neoc, and (bench.lute.luau) a validator written by hand
-- in Luau for this one schema, on Lute (bench.lute.luau explains why it is not a library). The same calls run on both sides,
-- over the lists in workloads.lua.
local harness = require("harness")
local workloads = require("workloads")
local jsonschema = require("jsonschema")

local schema = assert(jsonschema.compile(workloads.schema))
local small = workloads.users(workloads.sizes.small)
local large = workloads.users(workloads.sizes.large)
local last_broken = workloads.users(workloads.sizes.large, workloads.last_of(workloads.sizes.large))
local every_tenth = workloads.users(workloads.sizes.large, workloads.every_tenth)

-- The number of violations of a list, the same on both sides.
local function violations(list)
    local _, err = schema:validate(list)
    return err and #err.violations or 0
end

harness.run({
    { name = "is_valid_small", fn = function(list) return schema:is_valid(list) end, input = small },
    { name = "is_valid_large", fn = function(list) return schema:is_valid(list) end, input = large },
    { name = "is_valid_last_broken", fn = function(list) return schema:is_valid(list) end, input = last_broken },
    { name = "validate_every_tenth_broken", fn = violations, input = every_tenth },
})
