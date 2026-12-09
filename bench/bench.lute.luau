-- jsonschema's reference for the kit's bench: the same work as bench.lua, by a small JSON Schema interpreter written in
-- Luau for this bench, on the pinned Lute, with Lute's own @std/json reading the schema. It is what a script does
-- without this module. It is not a published library: none was pinned and checked for this bench, so the comparison is
-- this module (every keyword of every draft, with formats and references) against an interpreter of just the keywords
-- workloads.lua's schema uses (type, required, properties, additionalProperties, items, minLength, maxLength), which
-- reads the schema document at run time as the module does. Read the ratio that way: the reference does less.
-- Lute hands a script its arguments through @lute/process, so the script passes them to the harness.
local harness = require("./harness")
local json = require("@std/json")
local process = require("@lute/process")
local workloads = require("./workloads")

-- Text length as JSON Schema counts it: in characters, not bytes.
local function length(text: string): number
	return utf8.len(text) or #text
end

local function is_type(value: any, name: string): boolean
	if name == "string" then
		return type(value) == "string"
	elseif name == "object" or name == "array" then
		-- Luau has one kind of table: this interpreter does not tell a list from a record
		return type(value) == "table"
	end
	error("type " .. name .. " is not supported by this interpreter")
end

-- The number of rules `value` breaks in `schema`, counting each once; with `first`, stops as soon as one is broken.
local function broken(schema: any, value: any, first: boolean): number
	local expected = schema.type
	if expected ~= nil and not is_type(value, expected) then
		return 1
	end
	local count = 0
	if type(value) == "string" then
		local n = length(value)
		if schema.minLength ~= nil and n < schema.minLength then
			count += 1
		end
		if schema.maxLength ~= nil and n > schema.maxLength then
			count += 1
		end
	elseif type(value) == "table" then
		if schema.items ~= nil then
			for _, item in value do
				count += broken(schema.items, item, first)
				if first and count > 0 then
					return count
				end
			end
		end
		if schema.required ~= nil then
			for _, key in schema.required do
				if value[key] == nil then
					count += 1
				end
			end
			if first and count > 0 then
				return count
			end
		end
		local properties = schema.properties
		for key, member in value do
			local member_schema = if properties ~= nil then properties[key] else nil
			if member_schema ~= nil then
				count += broken(member_schema, member, first)
			elseif schema.additionalProperties == false then
				count += 1
			end
			if first and count > 0 then
				return count
			end
		end
	end
	return count
end

local schema = json.deserialize(workloads.schema)

-- `schema:is_valid(list)`.
local function is_valid(list: any): boolean
	return broken(schema, list, true) == 0
end

-- The number of violations `schema:validate(list)` reports.
local function violations(list: any): number
	return broken(schema, list, false)
end

local small = workloads.users(workloads.sizes.small)
local large = workloads.users(workloads.sizes.large)
local last_broken = workloads.users(workloads.sizes.large, workloads.last_of(workloads.sizes.large))
local every_tenth = workloads.users(workloads.sizes.large, workloads.every_tenth)

harness.run({
	{ name = "is_valid_small", fn = is_valid, input = small },
	{ name = "is_valid_large", fn = is_valid, input = large },
	{ name = "is_valid_last_broken", fn = is_valid, input = last_broken },
	{ name = "validate_every_tenth_broken", fn = violations, input = every_tenth },
}, process.args)
