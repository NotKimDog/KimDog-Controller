local memory = ac.writeMemoryMappedFile("KimDogAssettoCorsaCsp",
    "uint32_t seqStart; uint32_t version; float values[40]; uint32_t seqEnd;")
local sequence = 0
local elapsed = 0

local function number(value)
    if type(value) == "boolean" then return value and 1 or 0 end
    return type(value) == "number" and value or 0/0
end

function script.update(dt)
    elapsed = elapsed + dt
    if elapsed < 0.05 then return end
    elapsed = 0
    local car = ac.getCar(0)
    if not car then return end
    sequence = sequence % 2147483646 + 1
    memory.seqStart = sequence
    memory.version = 1
    local values = memory.values
    local fields = { "driftPoints", "driftInstantPoints", "driftComboCounter", "isDriftValid",
        "waterTemperature", "oilTemperature", "oilPressure", "exhaustTemperature",
        "batteryVoltage", "bodyWetness", "distanceDrivenSessionKm", "poweredWheelsSpeed" }
    for i, field in ipairs(fields) do values[i - 1] = number(car[field]) end
    for i = 0, 3 do
        local wheel = car.wheels[i]
        local offset = 12 + i * 7
        local wheelFields = { "surfaceGrip", "surfaceDirt", "surfaceDamping", "waterThickness",
            "toeIn", "tyreLoadedRadius", "suspensionDamage" }
        for j, field in ipairs(wheelFields) do values[offset + j - 1] = number(wheel and wheel[field]) end
    end
    memory.seqEnd = sequence
end

function windowMain()
    ui.text("Publishing local telemetry to KimDog Controller.")
end
