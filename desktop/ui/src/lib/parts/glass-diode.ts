// Shared geometry for the axial diode art (diode, diode-schottky, diode-zener). Footprint frame, mm,
// pin 0 at the origin. The art box is the footprint box: the lead wire spans its full width and the
// body spans its full height (the body diameter), so the drawn bounds equal the hit box.
import type { LocalBody } from '../components/canvas/partBody';

/** Body length (mm). The body diameter is the footprint height. */
const BODY_LEN = 5;
/** Cathode band: width and gap from the cathode end of the body (mm). */
const BAND_W = 0.9;
const BAND_GAP = 0.6;
/** Corner radius of the body (mm). The band stays clear of the rounded ends. */
const BODY_R = 0.6;

export interface AxialDiode {
  /** Lead wire, from the left to the right edge of the box, at y = 0. */
  x0: number;
  x1: number;
  /** Body rectangle. */
  bodyX: number;
  bodyY: number;
  bodyW: number;
  bodyH: number;
  r: number;
  /** Cathode band rectangle (full body height). */
  bandX: number;
  bandW: number;
}

export function axialDiode(body: LocalBody, pins: { name: string; x: number }[]): AxialDiode {
  const ax = pins.find((p) => p.name === 'anode')?.x ?? 0;
  const kx = pins.find((p) => p.name === 'cathode')?.x ?? body.cx * 2;
  const cathodeRight = kx >= ax;
  const bodyX = body.cx - BODY_LEN / 2;
  const bodyEnd = bodyX + BODY_LEN;
  return {
    x0: body.cx - body.w / 2,
    x1: body.cx + body.w / 2,
    bodyX,
    bodyY: body.cy - body.h / 2,
    bodyW: BODY_LEN,
    bodyH: body.h,
    r: BODY_R,
    bandX: cathodeRight ? bodyEnd - BAND_GAP - BAND_W : bodyX + BAND_GAP,
    bandW: BAND_W,
  };
}
