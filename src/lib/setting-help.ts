// What each setting does, in plain words, keyed by the setting's own key.
const HELP: Record<string, string> = {
  // Wheel base presets.
  maximumSteeringAngle: "How far the wheel turns from one stop to the other.",
  maximumGameSteeringAngle: "The rotation that counts as full lock in the game. Usually the same as the steering range.",
  softLimitStrength: "How firm the stop feels when you reach the end of the steering range.",
  gameForceFeedbackStrength: "How strong the game’s force feedback is at the wheel.",
  maximumTorque: "The most torque the motor may use, as a share of what the base can give.",
  gameForceFeedbackFilter: "Fills the gaps between the game’s force updates. Higher is smoother, with less fine detail.",
  maximumSteeringSpeed: "The fastest the motor may spin the wheel.",
  gameForceFeedbackReversal: "Flips the direction of force feedback. Only for a game that pushes the wheel the wrong way.",
  mechanicalDamper: "Resistance from the base itself that grows the faster you turn.",
  mechanicalFriction: "A steady drag from the base itself as you turn.",
  naturalInertiaV2: "How heavy the wheel feels to get moving and to stop.",
  mechanicalSpringStrength: "Pulls the wheel back to the middle, whatever the game is doing.",
  speedDependentDamping: "Extra damping above the start speed, to steady the wheel at pace.",
  initialSpeedDependentDamping: "The speed where speed-dependent damping begins.",
  setGameSpringValue: "Scales the spring effect the game asks for.",
  setGameDampingValue: "Scales the damping effect the game asks for.",
  setGameInertiaValue: "Scales the inertia effect the game asks for.",
  setGameFrictionValue: "Scales the friction effect the game asks for.",
  forceCurve: "Reshapes the game’s forces. Raise the low points to feel small forces more, or lower them for a calmer centre.",
  equaliser: "Boosts or cuts the game’s forces by how fast they shake. Low bands are weight and bumps, high bands are fine texture.",

  // Kept on the wheel base.
  softStiffness: "How sharply the stop pushes back once you reach it.",
  softRetain: "Keeps the game’s forces playing while you lean on the stop.",
  road: "How much fine road detail comes through the wheel.",
  softRestart: "Restarts the base’s own software without switching its power off. Use it if the wheel has no force feedback or is acting oddly. It disconnects for a few seconds, then comes back with your settings.",
  wheelInertia: "How heavy your rim is, used by hands-off protection. Only change it if protection misbehaves or the rim is from another maker.",
  protection: "Holds the wheel back from spinning up when you let go of it.",
  protectionMode: "Two styles of hands-off protection. MOZA does not say how they differ.",
  temperatureStrategy: "How hot the motor may get before the base eases off. Full allows slightly higher temperatures than Reserved. It stays the same whichever preset you use.",
  forceFeedback: "Switches the motor’s force feedback on or off.",
  workMode: "Standby stops the base driving the motor.",
  baseLight: "The status light on the base.",
  bluetooth: "The base’s Bluetooth radio, used by MOZA’s phone app.",
  startupTune: "The tune the base plays when it powers on.",
  interpolation: "Fills the gaps between the game’s force updates. Higher is smoother but slightly softer.",
  startupSound: "Whether the base plays its tune when it powers on.",
  startupVolume: "How loud the startup tune is.",

  // Steering wheel.
  paddles: "How the clutch paddles report: as buttons, as one shared clutch with a bite point, or as two separate axes.",
  bitePoint: "Where the clutch sits when you let go of one paddle in combined mode.",
  stick: "Makes a thumb stick act as the D-pad.",
  paddleAdaptive: "MOZA does not document what these two values do.",
  paddleButton: "MOZA does not document what these two values do.",
  knob: "Whether turning this knob sends button presses or works as a knob.",
  combo: "A shortcut built into the wheel. Turn it off if you set it off by accident.",

  // Pedals, handbrake and shifter.
  direction: "Reverses the axis if it reads backwards.",
  rangeStart: "Travel below this point reads as nothing.",
  rangeEnd: "The point where the input reads as fully pressed.",
  curve: "What the game receives at this point of the travel.",
  gameCompat: "For a better experience in Forza Horizon. While on, games see the device differently and it may reconnect, so turn it off again for other games.",
  brakeSensor: "How much of the brake reading comes from pressure on the load cell rather than pedal travel.",
  mode: "Whether the handbrake works as a smooth axis or an on and off button.",
  threshold: "How far you pull before the button registers.",
  paddleSync: "Makes the sequential shifter send the same buttons as the wheel’s paddles.",
  lightBrightness: "How bright the shifter’s button lights are.",
  lightOne: "The colour of the first button on the shifter.",
  lightTwo: "The colour of the second button on the shifter.",
};

/** The explanation for a setting, or nothing if there is none to give. */
export function helpFor(key: string): string | undefined {
  if (HELP[key]) return HELP[key];
  if (/^knob\d/.test(key)) return HELP.knob;
  if (/^combo/.test(key)) return HELP.combo;
  if (/Direction$/.test(key)) return HELP.direction;
  if (/(^m|M)in$/.test(key)) return HELP.rangeStart;
  if (/(^m|M)ax$/.test(key)) return HELP.rangeEnd;
  if (/(^y|Y)\d$/.test(key)) return HELP.curve;
  return undefined;
}
