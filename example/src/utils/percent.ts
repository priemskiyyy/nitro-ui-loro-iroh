/** `share` of the free width or height as a layout length: 0.25 is 25%. */
export const percent = (share: number): `${number}%` =>
  // A percentage length is typed `${number}%`, which only a number in the template gives, not String's string.
  // eslint-disable-next-line @typescript-eslint/restrict-template-expressions
  `${share * 100}%`;
