local M = {}
local unavailable = 0/0

local function number(value)
  if type(value) == "boolean" then return value and 1 or 0 end
  if type(value) == "number" then return value end
  return unavailable
end

function M.getAddress() return "127.0.0.1" end
function M.getPort() return 4446 end
function M.getMaxUpdateRate() return 30 end
function M.isPhysicsStepUsed() return false end
function M.init() end
function M.reset() end

function M.getStructDefinition()
  return [[
    char marker[4];
    unsigned version;
    float vehicle[16];
    unsigned wheelCount;
    float wheel[128];
  ]]
end

local wheelFields = {
  "angularVelocity", "lastSlip", "lastSideSlip", "downForce",
  "propulsionTorque", "brakeSurfaceTemperature", "brakeCoreTemperature", "radius"
}

function M.fillStruct(packet)
  local e = electrics.values
  local engines = powertrain.getDevicesByCategory("engine") or {}
  local engine = engines[1]
  local values = {
    [1] = e.wheelspeed or e.airspeed, [2] = e.rpm,
    [3] = engine and engine.maxRPM, [4] = e.gearIndex,
    [5] = e.throttle, [6] = e.brake, [7] = e.clutch, [8] = input.steering,
    [9] = e.fuel, [10] = e.watertemp, [11] = e.oiltemp,
    [12] = e.turboBoost, [13] = e.parkingbrake,
    [14] = engine and engine.outputTorque1, [15] = e.engineRunning,
    [16] = e.airspeed
  }
  packet.marker = "KDB1"
  packet.version = 1
  for i=1,16 do packet.vehicle[i - 1] = number(values[i]) end

  local count = 0
  local allWheels = wheels.wheels or {}
  for i=0,15 do
    local wheel = allWheels[i]
    if wheel then
      for j, name in ipairs(wheelFields) do packet.wheel[count * 8 + j - 1] = number(wheel[name]) end
      count = count + 1
    end
  end
  packet.wheelCount = count
end

return M
