// What to tell someone once a game's telemetry has been set up.
const messages: Record<string, string> = {
  "dirt-rally-2": "UDP enabled. Reopen the game and start a stage.",
  "dirt-rally": "UDP enabled. Reopen the game and start a stage.",
  "dirt-4": "UDP enabled. Reopen the game and start a stage.",
  automobilista: "rFactor Shared Memory Map installed. Reopen the game and enter a driving session.",
  "ea-sports-wrc": "KimDog Controller’s UDP target is enabled. Reopen the game and start a stage.",
  "carx-drift-racing-online": "KiNO, KSL and ErinsMod are installed. Open ErinsMod in CarX and turn on OutGauge API.",
  ac: "KimDog Telemetry installed. Open it from the Assetto Corsa in-game app sidebar if needed.",
  "beamng-drive": "KimDog Telemetry installed. In BeamNG.drive, enable Other UDP protocols to send engine and wheel data.",
  rfactor1: "rFactor Shared Memory Map installed. Reopen the game and enter a driving session.",
  rfactor2: "rFactor 2 Shared Memory Map installed. Reopen the game and enter a driving session.",
};

export const installedMessage = (game: string, destination: string) =>
  messages[game] ??
  (game.startsWith("fs") ? "Enable the KimDog Telemetry mod for your save. " : "Start the game and enter a driving session. ") + destination;
