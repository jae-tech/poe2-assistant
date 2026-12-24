-- Runs Path of Building 2 without a window and answers one JSON request per
-- line on stdin with one JSON line on stdout. Started by crates/pob.

local reply_to = io.stdout
-- Path of Building prints progress; keep that away from the answers.
print = function(...)
	local parts = {}
	for i = 1, select("#", ...) do
		parts[i] = tostring((select(i, ...)))
	end
	io.stderr:write(table.concat(parts, "\t"), "\n")
end

dofile("HeadlessWrapper.lua")
local json = require("dkjson")
local planner = require("Modules.BuildExportPoE2")

local ENEMIES = { { id = "normal", setting = "None" }, { id = "boss", setting = "Pinnacle" } }
local MAX_SKILLS = 3
local JEWEL = "^Jewel %d+$"
local base -- numbers of the loaded build, by skill group and enemy
local skills
local jewels = {} -- by slot, as passives

-- A jewel as one more passive. Which socket of the tree holds it is not known,
-- and only jewels with a radius would care.
local function jewel_node(slot, item)
	local modList = new("ModList"):ModList()
	modList:AddList(item.modList)
	return { id = slot, type = "Jewel", dn = slot, modList = modList, grantedSkills = {}, allocMode = 0 }
end

-- The damage per second of one skill, with `override` naming a swapped item.
local function damage(skill, enemy, override)
	build.mainSocketGroup = skill.group
	skill.gem.statSet = { [skill.id] = skill.part }
	build.configTab.input.enemyIsBoss = enemy.setting
	build.configTab:BuildModList()
	-- What Path of Building's own item comparison does for one swap.
	local calcs = build.calcsTab.calcs
	override = override or {}
	local worn = {}
	for slot, node in pairs(jewels) do
		worn[slot] = node
	end
	local slot = override.repSlotName
	if slot and slot:match(JEWEL) then
		worn[slot] = jewel_node(slot, override.repItem)
		override = {}
	end
	if next(worn) then
		override.addNodes = {}
		for _, node in pairs(worn) do
			override.addNodes[node] = true
		end
	end
	local env = calcs.initEnv(build, "CALCULATOR", override)
	env.triggerSourceCache = {}
	calcs.perform(env, true)
	return env.player.output.TotalDPS or 0
end

local function is_attackable(group)
	local active = group.displaySkillList and group.displaySkillList[group.mainActiveSkill or 1]
	-- A group with a source is granted, such as the weapon's plain attack.
	if not active or group.source or not group.gemList[1] or not group.gemList[1].gemData then
		return false
	end
	-- Auras and heralds hold spirit; they are not what the player presses.
	return not active.skillTypes[SkillType.HasReservation]
end

local function new_item(text)
	local item = new("Item"):Item(text)
	if not item.base then
		error("unknown base type")
	end
	item:BuildModList()
	return item
end

local function ignored_lines(item)
	local out = {}
	for _, list in ipairs({ item.enchantModLines, item.runeModLines, item.implicitModLines, item.explicitModLines }) do
		for _, line in ipairs(list) do
			if line.extra then
				out[#out + 1] = line.line
			end
		end
	end
	return out
end

local operations = {}

-- Puts the items on. Returns the slots whose item is not known, and by slot the
-- lines that do not count.
local function wear(items)
	local ignored, lines = {}, {}
	for slot, text in pairs(items) do
		local ok, item = pcall(new_item, text)
		if ok then
			if slot:match(JEWEL) then
				jewels[slot] = jewel_node(slot, item)
			else
				build.itemsTab:AddItem(item, true)
				build.itemsTab.slots[slot]:SetSelItemId(item.id)
			end
			lines[slot] = setmetatable(ignored_lines(item), { __jsontype = "array" })
		else
			ignored[#ignored + 1] = slot
		end
	end
	build.itemsTab:PopulateSlots()
	return setmetatable(ignored, { __jsontype = "array" }), setmetatable(lines, { __jsontype = "object" })
end

local function new_character(level)
	base, skills, jewels = nil, nil, {}
	newBuild()
	build.characterLevel = level
	build.characterLevelAutoMode = false
	build.controls.characterLevel:SetText(tostring(level))
end

-- { level, build = { ascendancy, passives, skills }, items = { [slot] = text } }
-- The passives and skills must already be the ones for that level.
function operations.load(request)
	new_character(request.level)
	build.skillsTab.defaultGemLevel = "characterLevel"
	local unknown, disconnected = planner.ImportTree(build.spec, request.build)
	local set = build.skillsTab.skillSets[build.skillsTab.activeSkillSetId]
	for _, id in ipairs(planner.ImportSkills(build.skillsTab, set, request.build)) do
		unknown[#unknown + 1] = id
	end
	local ignored, lines = wear(request.items)
	build.buildFlag = true
	runCallback("OnFrame")

	base, skills = {}, {}
	for index, group in ipairs(build.skillsTab.socketGroupList) do
		if #skills < MAX_SKILLS and is_attackable(group) then
			local effect = group.displaySkillList[group.mainActiveSkill or 1].activeEffect.grantedEffect
			local best, best_numbers
			-- Many skills hit in several ways. The strongest one stands for the skill.
			for part = 1, math.max(1, effect.statSets and #effect.statSets or 1) do
				local gem = group.gemList[1]
				local skill = { group = index, gem = gem, id = effect.id, part = part, name = gem.gemData.name }
				local numbers = {}
				for _, enemy in ipairs(ENEMIES) do
					numbers[enemy.id] = damage(skill, enemy)
				end
				if numbers.normal > (best_numbers and best_numbers.normal or 0) then
					best, best_numbers = skill, numbers
				end
			end
			if best then
				skills[#skills + 1] = best
				base[best.name] = best_numbers
			end
		end
	end
	local names = {}
	for i, skill in ipairs(skills) do
		names[i] = skill.name
	end
	return {
		skills = setmetatable(names, { __jsontype = "array" }),
		unknown = setmetatable(unknown, { __jsontype = "array" }),
		disconnected = disconnected,
		ignoredLines = lines,
		ignoredSlots = ignored,
	}
end

-- { slot, item }: what changes when the item goes into the slot.
function operations.compare(request)
	assert(base, "no build is loaded")
	local item = new_item(request.item)
	local out = {}
	for _, skill in ipairs(skills) do
		for _, enemy in ipairs(ENEMIES) do
			out[#out + 1] = {
				skill = skill.name,
				enemy = enemy.id,
				before = base[skill.name][enemy.id],
				after = damage(skill, enemy, { repSlotName = request.slot, repItem = item }),
			}
		end
	end
	return {
		skills = setmetatable(out, { __jsontype = "array" }),
		ignored = setmetatable(ignored_lines(item), { __jsontype = "array" }),
	}
end

local ELEMENTS = { "Fire", "Cold", "Lightning", "Chaos" }

-- { level, penalty, passives = { id }, rewards = { Fire = 10 }, items }
-- The resistances of a character without its skills. Takes the place of the
-- loaded build.
function operations.resistances(request)
	new_character(request.level)
	build.configTab.input.resistancePenalty = request.penalty
	build.configTab:BuildModList()
	local ignored, lines = wear(request.items)

	local wanted, nodes, unknown = {}, {}, {}
	for _, id in ipairs(request.passives) do
		wanted[id] = true
	end
	-- One by one, because the ones that connect them may not be known.
	for _, node in pairs(build.spec.nodes) do
		if node.stringId and wanted[node.stringId] then
			nodes[node] = true
			wanted[node.stringId] = nil
		end
	end
	for id in pairs(wanted) do
		unknown[#unknown + 1] = id
	end
	for _, jewel in pairs(jewels) do
		nodes[jewel] = true
	end
	local rewards = new("ModList"):ModList()
	for element, value in pairs(request.rewards) do
		rewards:NewMod(element .. "Resist", "BASE", value, "Quest")
	end
	local quests = { id = "Quests", type = "Normal", dn = "Quests", isQuestReward = true, modList = rewards, grantedSkills = {}, allocMode = 0 }
	nodes[quests] = true

	build.buildFlag = true
	runCallback("OnFrame")
	local calcs = build.calcsTab.calcs
	local env = calcs.initEnv(build, "CALCULATOR", { addNodes = nodes })
	calcs.perform(env, true)
	local out = { unknown = setmetatable(unknown, { __jsontype = "array" }), ignoredLines = lines, ignoredSlots = ignored }
	for _, element in ipairs(ELEMENTS) do
		out[element:lower()] = math.floor(env.player.output[element .. "ResistTotal"])
	end
	return out
end

local function answer(value)
	reply_to:write(json.encode(value), "\n")
	reply_to:flush()
end

answer({ ready = true })
for line in io.lines() do
	local request = json.decode(line)
	local operation = request and operations[request.op]
	if not operation then
		answer({ error = "unknown request" })
	else
		local ok, result = pcall(operation, request)
		answer(ok and { ok = result } or { error = tostring(result) })
	end
end
