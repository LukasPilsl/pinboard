// Board data shapes shared by api.ts (Tauri command / browser mock) and the canvas.
export interface Shape {
  t: 'polygon' | 'circle' | 'line' | 'arc' | 'rounded_rect';
  color?: string;
  [k: string]: any;
}
export interface ArtLabel {
  text: string;
  x_mm: number;
  y_mm: number;
  size_mm: number;
  rotation_deg: number;
  color_role: string;
}
export interface ArtComponent {
  name: string;
  kind: string;
  bbox: [number, number, number, number];
  shapes: Shape[];
}
export interface BoardArt {
  name: string;
  width_mm: number;
  height_mm: number;
  layers: { kind: string; shapes: Shape[] }[];
  labels: ArtLabel[];
  components: ArtComponent[];
}
export interface HeaderDef {
  name: string;
  x_mm: number;
  y_mm: number;
  rows?: number;
  cols?: number;
  pins?: string[];
}
export interface PinDef {
  name: string;
  port?: string;
  bit?: number;
  digital?: number;
  analog?: number;
  pwm?: { timer: number; channel: string };
  uart?: { n: number; role: string };
  spi?: string;
  i2c?: string;
  ext_interrupt?: number;
}
export interface BoardToml {
  name: string;
  mcu: string;
  clock_hz?: number;
  layout: { width_mm: number; height_mm: number; headers: HeaderDef[] };
  pins: PinDef[];
}
/** What `get_board(id)` returns. */
export interface BoardData {
  id: string;
  board: BoardToml;
  art: BoardArt;
}
