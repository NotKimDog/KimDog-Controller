// Where each button number sits on Pit House's large device pictures.

/** A number's circle, and the line from it to the control. */
export type Callout = { button: number; x: number; y: number; line?: [number, number][]; arrow?: Arrow };
/** Which way a stick or thumb wheel is pushed, in degrees from up. */
type Arrow = 0 | 90 | 180 | 270;
export type ButtonMap = {
  /** The drawing's own coordinates. */
  view: [number, number, number, number];
  /** Where the picture goes in them. */
  picture: { x: number; y: number; width: number; height: number };
  radius: number;
  callouts: Callout[];
  /** Numbered lamps on the picture, for wheels whose positions are known. */
  lights?: { indicators: { x: number; y: number }; buttons: [number, number][] };
};

const stack = (x: number, y: number, step: number, buttons: number[], dot?: [number, number]): Callout[] =>
  buttons.map((button, index) => ({
    button, x, y: y + index * step,
    line: dot && index === buttons.length - 1 ? [[x, y + index * step], dot] : undefined,
  }));

/** The label above its control: the line leaves from the lowest number. */
const above = stack;
/** The label below its control: the line leaves from the highest number. */
const below = (x: number, y: number, step: number, buttons: number[], dot: [number, number]): Callout[] =>
  buttons.map((button, index) => ({ button, x, y: y + index * step, line: index ? undefined : [[x, y], dot] }));

const row = (button: number, x: number, y: number, elbow: number, dot: [number, number]): Callout => {
  const edge = x < 920 ? x + 52 : x - 52;
  return { button, x, y, line: [[edge, y], [elbow, y], dot] };
};

// The TSW picture is square, and fills the height of an 1843 by 1440 drawing.
const onWheel = (x: number, y: number): [number, number] => [x * 1.992 + 206, y * 1.992 + 8];

const TSW: ButtonMap = {
  view: [0, 40, 1843, 1360],
  picture: { x: 201.5, y: 0, width: 1440, height: 1440 },
  radius: 40,
  callouts: [
    row(22, 175, 129, 520, [665, 596]), row(23, 175, 236, 428, [666, 643]),
    { button: 46, x: 175, y: 366, arrow: 0 }, { button: 45, x: 175, y: 452, arrow: 180, line: [[228, 406], [405, 406], [553, 635]] },
    row(19, 175, 581, 353, [482, 639]), row(20, 175, 688, 338, [481, 677]), row(21, 175, 795, 339, [478, 716]),
    { button: 5, x: 175, y: 901, arrow: 180 }, { button: 8, x: 78, y: 999, arrow: 90 }, { button: 7, x: 175, y: 1097, arrow: 0 },
    { button: 6, x: 273, y: 999, arrow: 270, line: [[320, 999], [429, 999], [590, 710]] },
    row(24, 175, 1203, 446, [676, 687]), row(25, 175, 1310, 562, [685, 730]),
    row(35, 1666, 129, 1323, [1177, 596]), row(36, 1666, 236, 1414, [1176, 643]),
    { button: 48, x: 1666, y: 366, arrow: 0 }, { button: 47, x: 1666, y: 452, arrow: 180, line: [[1615, 406], [1437, 406], [1290, 635]] },
    row(32, 1666, 581, 1489, [1360, 639]), row(33, 1666, 688, 1504, [1361, 677]), row(34, 1666, 795, 1504, [1364, 716]),
    { button: 9, x: 1666, y: 901, arrow: 180 }, { button: 10, x: 1764, y: 999, arrow: 270 }, { button: 11, x: 1666, y: 1097, arrow: 0 },
    { button: 12, x: 1569, y: 999, arrow: 90, line: [[1522, 999], [1414, 999], [1252, 710]] },
    row(37, 1666, 1203, 1396, [1166, 687]), row(38, 1666, 1310, 1280, [1157, 730]),
  ],
  lights: {
    indicators: { x: 924, y: 370 },
    // Lamps 1 to 14, down the left then up the right.
    buttons: [
      onWheel(138, 317), onWheel(138, 337), onWheel(138, 357), onWheel(240, 364), onWheel(237, 342),
      onWheel(232, 320), onWheel(230, 298), onWheel(488, 298), onWheel(486, 320), onWheel(482, 342),
      onWheel(480, 364), onWheel(581, 357), onWheel(579, 337), onWheel(579, 317),
    ],
  },
};

const STALKS: ButtonMap = {
  view: [0, -10, 1600, 890],
  picture: { x: 0, y: 0, width: 1600, height: 900 },
  radius: 20,
  callouts: [
    ...above(120, 40, 42, [1, 2, 3], [120, 223]),
    ...above(242, 16, 42, [4, 5, 6, 7], [242, 233]),
    ...above(352, 52, 42, [8, 9, 10], [352, 237]),
    { button: 25, x: 170, y: 635 },
    ...below(396, 732, 42, [26, 27, 28], [396, 621]),
    ...below(1230, 390, 42, [19, 20, 21, 22, 23, 24], [1230, 276]),
    ...below(1366, 362, 42, [14, 15, 16, 17, 18], [1366, 251]),
    ...below(1475, 352, 42, [11, 12, 13], [1475, 242]),
  ],
};

export const buttonMap = (name: string): ButtonMap | undefined =>
  name === "MOZA TSW Wheel" ? TSW : /multi-function stalk/i.test(name) ? STALKS : undefined;
