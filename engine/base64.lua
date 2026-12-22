-- Stands in for Path of Building's base64 library, which is under the GNU
-- Library GPL. It is only used for sharing and downloading builds, and the
-- engine does neither.
local function unused()
	error("base64 is not available in the engine")
end
return { encode = unused, decode = unused }
