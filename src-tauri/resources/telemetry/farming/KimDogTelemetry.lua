local gameYear = KIMDOG_GAME_YEAR
local exporter = { retry = 500, elapsed = 0, sequence = 0, loggedError = false }
local escapeMap = { ['"'] = '\\"', ['\\'] = '\\\\', ['\n'] = '\\n', ['\r'] = '\\r', ['\t'] = '\\t' }

local function quote(value)
    return '"' .. value:gsub('[%z\1-\31\\"]', function(char)
        return escapeMap[char] or string.format("\\u%04x", string.byte(char))
    end) .. '"'
end

local function encode(value)
    local kind = type(value)
    if kind == "string" then return quote(value) end
    if kind == "boolean" then return tostring(value) end
    if kind == "number" then
        if value == value and math.abs(value) < math.huge then return tostring(value) end
        return "null"
    end
    local fields = {}
    for key, item in pairs(value) do
        fields[#fields + 1] = quote(key) .. ":" .. encode(item)
    end
    return "{" .. table.concat(fields, ",") .. "}"
end

local function call(object, method, ...)
    local fn = object and object[method]
    if type(fn) ~= "function" then return nil end
    local ok, value = pcall(fn, object, ...)
    if ok then return value end
end

local function scalar(target, label, value)
    local kind = type(value)
    if kind == "number" or kind == "boolean" then
        target[label] = value
    elseif kind == "string" and value ~= "" then
        target[label] = value
    end
end

local function fields(target, object, prefix, names)
    if object == nil then return end
    for _, name in ipairs(names) do scalar(target, prefix .. name, object[name]) end
end

local function vector(target, prefix, unit, getter, node)
    if type(getter) ~= "function" or not node or node == 0 then return end
    local ok, x, y, z = pcall(getter, node)
    if not ok then return end
    scalar(target, prefix .. " X (" .. unit .. ")", x)
    scalar(target, prefix .. " Y (" .. unit .. ")", y)
    scalar(target, prefix .. " Z (" .. unit .. ")", z)
end

local function vehicleDetails(vehicle, target, prefix, remaining, visited)
    if remaining.count == 0 or visited[vehicle] then return end
    remaining.count = remaining.count - 1
    visited[vehicle] = true
    scalar(target, prefix .. "Name", call(vehicle, "getFullName"))
    scalar(target, prefix .. "Speed (km/h)", call(vehicle, "getLastSpeed"))
    scalar(target, prefix .. "Damage (0–1)", call(vehicle, "getDamageAmount"))
    scalar(target, prefix .. "Wear (0–1)", call(vehicle, "getWearTotalAmount"))
    scalar(target, prefix .. "Dirt (0–1)", call(vehicle, "getDirtAmount"))
    scalar(target, prefix .. "AI active", call(vehicle, "getIsAIActive"))
    scalar(target, prefix .. "Implement lowered", call(vehicle, "getIsLowered"))
    scalar(target, prefix .. "Implement switched on", call(vehicle, "getIsTurnedOn"))
    scalar(target, prefix .. "Active farm ID", call(vehicle, "getActiveFarm"))
    scalar(target, prefix .. "Price", call(vehicle, "getPrice"))
    scalar(target, prefix .. "Resale price", call(vehicle, "getSellPrice"))
    if type(vehicle.operatingTime) == "number" then
        scalar(target, prefix .. "Operating time (s)", vehicle.operatingTime / 1000)
    end
    fields(target, vehicle, prefix, {"isBroken", "movingDirection"})

    for i, _ in ipairs(call(vehicle, "getFillUnits") or {}) do
        if i > 24 then break end
        local fill = prefix .. "Tank " .. i .. " "
        local fillType = call(vehicle, "getFillUnitFillType", i)
        scalar(target, fill .. "level (L)", call(vehicle, "getFillUnitFillLevel", i))
        scalar(target, fill .. "capacity (L)", call(vehicle, "getFillUnitCapacity", i))
        scalar(target, fill .. "fill type ID", fillType)
        local info = fillType and call(g_fillTypeManager, "getFillTypeByIndex", fillType)
        scalar(target, fill .. "material", info and info.title)
    end
    for i, component in ipairs(vehicle.components or {}) do
        if i > 6 then break end
        local name = prefix .. "Component " .. i .. " "
        vector(target, name .. "position", "m", getWorldTranslation, component.node)
        vector(target, name .. "rotation", "rad", getWorldRotation, component.node)
        vector(target, name .. "velocity", "m/s", getLinearVelocity, component.node)
        vector(target, name .. "angular velocity", "rad/s", getAngularVelocity, component.node)
    end
    for i, wheel in ipairs(vehicle.spec_wheels and vehicle.spec_wheels.wheels or {}) do
        if i > 16 then break end
        local name = prefix .. "Wheel " .. i .. " "
        fields(target, wheel, name, {"radius", "width", "isLeft", "steeringAngle", "isDriven"})
        fields(target, wheel.physics or wheel, name, {
            "isInContact", "hasGroundContact", "lastColor", "lastTerrainValue", "wheelSlip",
            "lastSpeed", "suspensionTravel", "tireGroundFrictionCoeff", "driveMode"
        })
    end
    for i, entry in ipairs(call(vehicle, "getAttachedImplements") or {}) do
        if entry.object and remaining.count > 0 then
            vehicleDetails(entry.object, target, prefix .. "Implement " .. i .. " ", remaining, visited)
        end
    end
end

local function snapshot(mission, year, sequence)
    local player = g_localPlayer or mission.player
    local vehicle = call(player, "getCurrentVehicle") or mission.controlledVehicle
    local info = mission.missionInfo or {}
    local environment = mission.environment or {}
    local frame = { schema = 1, game = year, sequence = sequence, in_vehicle = vehicle ~= nil, channels = {} }
    local channels = frame.channels
    local map = info.map
    scalar(channels, "Map", map and map.title)
    scalar(channels, "Map ID", map and map.id)
    fields(channels, info, "Save ", {"money", "timeScale", "timeScaleMultiplier", "playTime", "economicDifficulty"})
    fields(channels, environment, "Environment ", {"currentDay", "currentHour", "currentMinute", "currentSeason", "currentPeriod", "dayTime"})
    local weather = environment.weather
    scalar(channels, "Air temperature (°C)", call(weather, "getCurrentTemperature"))
    scalar(channels, "Rain intensity", call(weather, "getRainFallScale"))
    scalar(channels, "Snow height", call(weather, "getSnowHeight"))
    if not vehicle then return frame end

    local motor = call(vehicle, "getMotor")
    local motorized = vehicle.spec_motorized
    local drivable = vehicle.spec_drivable
    local lights = vehicle.spec_lights
    frame.speed_kmh = call(vehicle, "getLastSpeed")
    frame.rpm = call(motor, "getLastRealMotorRpm")
    frame.max_rpm = call(motor, "getMaxRpm")
    frame.gear = motor and motor.gear
    frame.engine_on = call(vehicle, "getIsMotorStarted")
    scalar(channels, "Minimum engine speed (RPM)", call(motor, "getMinRpm"))
    scalar(channels, "Engine load (0–1)", call(vehicle, "getMotorLoadPercentage") or call(vehicle, "getMotorLoad"))
    scalar(channels, "Maximum forward speed (km/h)", call(vehicle, "getSpeedLimit"))
    scalar(channels, "Fuel use (L/h)", motorized and motorized.lastFuelUsage)
    scalar(channels, "Clutch input (0–1)", motor and motor.clutchPedal)
    frame.clutch = motor and motor.clutchPedal
    scalar(channels, "Engine gear ratio", call(motor, "getGearRatio"))
    fields(channels, motor, "Engine ", {"gearGroup", "currentGearRatio", "targetGear", "targetGearGroup", "lastMotorRpm"})
    scalar(channels, "Gear display", call(vehicle, "getGearInfoToDisplay"))
    scalar(channels, "Engine temperature (°C)", motorized and motorized.motorTemperature and motorized.motorTemperature.value)
    scalar(channels, "Engine fan", motorized and motorized.motorFan and motorized.motorFan.enabled)
    scalar(channels, "Reverser direction", call(vehicle, "getReverserDirection"))
    if drivable then
        local forward = drivable.axisForward
        if type(forward) == "number" then
            frame.throttle = math.max(0, math.min(1, forward))
            frame.brake = math.max(0, math.min(1, -forward))
        end
        frame.steering = drivable.axisSide
        local cruise = drivable.cruiseControl
        if cruise then
            scalar(channels, "Cruise control speed (km/h)", cruise.speed)
            scalar(channels, "Cruise control state", cruise.state)
        end
    end
    if lights then
        fields(channels, lights, "Lights ", {"turnLightState", "beaconLightsActive", "lightsTypesMask", "highBeamLightsActive", "brakeLightsActive", "reverseLightsActive"})
        if Lights and lights.turnLightState ~= nil then
            frame.left = lights.turnLightState == Lights.TURNLIGHT_LEFT or lights.turnLightState == Lights.TURNLIGHT_HAZARD
            frame.right = lights.turnLightState == Lights.TURNLIGHT_RIGHT or lights.turnLightState == Lights.TURNLIGHT_HAZARD
        end
    end
    vehicleDetails(vehicle, channels, "", { count = 8 }, {})
    return frame
end

function exporter:deleteMap()
    if self.pipe then pcall(self.pipe.close, self.pipe) end
    self.pipe, self.retry, self.elapsed, self.sequence, self.loggedError = nil, 500, 0, 0, false
end

function exporter:update(dt)
    local mission = g_currentMission
    if not mission or not io or not io.open then return end
    local year = gameYear
    if not self.pipe then
        self.retry = self.retry + dt
        if self.retry < 500 then return end
        self.retry = 0
        self.pipe = io.open("\\\\.\\pipe\\KimDogFarming" .. year, "w")
        if not self.pipe then return end
    end
    self.elapsed = self.elapsed + dt
    if self.elapsed < 50 then return end
    self.elapsed = 0
    self.sequence = self.sequence + 1
    local ok, payload = pcall(function()
        local frame = snapshot(mission, year, self.sequence)
        local result = encode(frame)
        if #result > 60000 then
            -- Keep the live overview available if a modded vehicle reports unusually long strings.
            frame.channels = { ["Channel limit reached"] = true }
            result = encode(frame)
        end
        return result
    end)
    if not ok then
        if not self.loggedError then
            print("[KimDog Telemetry] Could not build frame: " .. tostring(payload))
            self.loggedError = true
        end
        return
    end
    self.loggedError = false
    -- GIANTS file methods can succeed without returning a Lua value.
    local writeOk, writeResult, writeError = pcall(self.pipe.write, self.pipe, payload .. "\n")
    local failed = not writeOk or writeResult == false or (writeResult == nil and writeError ~= nil)
    if not failed and type(self.pipe.flush) == "function" then
        local flushOk, flushResult, flushError = pcall(self.pipe.flush, self.pipe)
        failed = not flushOk or flushResult == false or (flushResult == nil and flushError ~= nil)
    end
    if failed then
        pcall(self.pipe.close, self.pipe)
        self.pipe = nil
        self.retry = 375
    end
end

addModEventListener(exporter)
