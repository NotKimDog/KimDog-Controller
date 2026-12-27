export type BaseHealth = { mcu: number | null; mosfet: number | null; motor: number | null; error: number | null; effects?: boolean[] };

export type Reading = { label: string; short: string; info: string; celsius: number };

/** The bands used for colouring. They are a guide, not MOZA's own limits. */
export const BANDS = [
  { below: 30, name: "Cold", colour: "var(--kmd-cold)" },
  { below: 55, name: "Normal", colour: "var(--kmd-live)" },
  { below: 70, name: "Warm", colour: "var(--kmd-warning)" },
  { below: Infinity, name: "Hot", colour: "var(--kmd-danger)" },
];

export const bandOf = (celsius: number) => BANDS.find((band) => celsius < band.below) ?? BANDS[BANDS.length - 1];

/** The base's temperature readings, skipping any it has not sent. */
export function baseTemperatures(health: BaseHealth | null): Reading[] {
  const readings = [
    {
      label: "Motor Temperature", short: "Motor", celsius: health?.motor,
      info: "The motor that turns the wheel and makes the force feedback. It warms up with strong forces over long drives.",
    },
    {
      label: "MOSFET Temperature", short: "MOSFET", celsius: health?.mosfet,
      info: "MOSFETs are the power switches that feed electricity to the motor. They heat up quickly when the forces are heavy.",
    },
    {
      label: "Controller Temperature", short: "Controller", celsius: health?.mcu,
      info: "The small computer (microcontroller) that runs the base and talks to your PC.",
    },
  ];
  return readings.flatMap((reading) => (reading.celsius == null ? [] : [{ ...reading, celsius: Math.round(reading.celsius) }]));
}
