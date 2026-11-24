import { describe, expect, it } from 'vitest';
import { LineBuffer, MAX_POINTS, MAX_SERIES, outgoingBytes, parseLine, PlotData } from './serial';

const enc = (s: string) => Array.from(new TextEncoder().encode(s));

describe('parseLine', () => {
  it('splits on comma, space and tab', () => {
    expect(parseLine('1, 2\t3.5').map((t) => t.value)).toEqual([1, 2, 3.5]);
  });
  it('reads labels and skips text', () => {
    expect(parseLine('a:1 hello b:-2e1')).toEqual([
      { label: 'a', value: 1 },
      { label: 'b', value: -20 },
    ]);
  });
  it('maps non-finite to NaN', () => {
    expect(parseLine('inf nan')[0].value).toBeNaN();
    expect(parseLine('inf nan')).toHaveLength(2);
  });
});

describe('LineBuffer', () => {
  it('keeps partial tail across chunks and strips CR', () => {
    const b = new LineBuffer();
    expect(b.push(enc('12\r\n3'))).toEqual(['12']);
    expect(b.push(enc('4\n'))).toEqual(['34']);
  });
  it('flushes an over-long line without a newline (tail capped at 64 KB)', () => {
    const b = new LineBuffer();
    const out = b.push(enc('x'.repeat(70_000)));
    expect(out.join('').length + b.partial.length).toBe(70_000);
    expect(b.partial.length).toBeLessThanOrEqual(65_536);
    expect(out.length).toBeGreaterThan(0);
  });
});

describe('PlotData', () => {
  it('creates series per label and pads missing values', () => {
    const p = new PlotData();
    p.feed(enc('a:1 b:2\na:3\n'));
    expect(p.series.map((s) => s.name)).toEqual(['a', 'b']);
    expect(p.series[0].values).toEqual([1, 3]);
    expect(p.series[1].values[0]).toBe(2);
    expect(p.series[1].values[1]).toBeNaN();
  });
  it('names unlabeled values and bounds history', () => {
    const p = new PlotData();
    for (let i = 0; i < MAX_POINTS + 5; i++) p.pushLine(`${i} ${i}`);
    expect(p.series.map((s) => s.name)).toEqual(['value1', 'value2']);
    expect(p.xs).toHaveLength(MAX_POINTS);
  });
});

describe('outgoingBytes', () => {
  it('appends the line ending', () => {
    expect(outgoingBytes('a', 'cr')).toEqual([97, 13]);
    expect(outgoingBytes('a', 'both')).toEqual([97, 13, 10]);
    expect(outgoingBytes('a', 'none')).toEqual([97]);
  });
});

describe('PlotData (ported from the egui plotter)', () => {
  const fed = (t: string) => {
    const d = new PlotData();
    d.feed(enc(t), 1);
    return d;
  };
  const ys = (d: PlotData, i: number) => d.series[i].values;

  it('unlabeled formats', () => {
    for (const [inp, n] of [['1,2,3\n', 3], ['1 2 3\n', 3], ['1\t2\t3\n', 3], ['5\n', 1], ['1, 2\r\n', 2]] as const) {
      expect(fed(inp).series.length, inp).toBe(n);
    }
    const d = fed('1,2,3\r\n');
    expect(d.series[0].name).toBe('value1');
    expect(ys(d, 2)).toEqual([3]);
  });
  it('labeled and mixed', () => {
    const d = fed('temp:23.5, hum:40\n');
    expect(d.series.map((s) => s.name)).toEqual(['temp', 'hum']);
    expect(ys(d, 1)).toEqual([40]);
    expect(fed('a:1 7 b:2\n').series.map((s) => s.name)).toEqual(['a', 'value2', 'b']);
  });
  it('duplicate labels: last wins', () => {
    const d = fed('a:1,a:2\n');
    expect(d.series).toHaveLength(1);
    expect(ys(d, 0)).toEqual([2]);
  });
  it('partial lines across feeds', () => {
    const d = new PlotData();
    d.feed(enc('1,'));
    d.feed(enc('2\n3'));
    expect(ys(d, 0)).toEqual([1]);
    d.feed(enc(',4\n'));
    expect(ys(d, 0)).toEqual([1, 3]);
    expect(ys(d, 1)).toEqual([2, 4]);
  });
  it('junk and special values', () => {
    expect(fed('hello world\n\n\u{1F600}\uFFFD 3\n').series).toHaveLength(1);
    const d = fed('-5 1e3 -2.5e-2 nan inf -inf 1e308\n');
    expect(d.series).toHaveLength(7);
    expect(ys(d, 0)).toEqual([-5]);
    expect(ys(d, 1)).toEqual([1000]);
    expect(ys(d, 3)[0]).toBeNaN();
    expect(ys(d, 4)[0]).toBeNaN();
    new PlotData().feed([0xff, 0xfe, 0x31, 0, 0x0a, 0x80]);
  });
  it('series and point caps', () => {
    const line = Array.from({ length: 40 }, (_, i) => `${i} `).join('');
    expect(fed(line + '\n').series).toHaveLength(MAX_SERIES);
    const d = new PlotData();
    for (let i = 0; i < MAX_POINTS + 50; i++) d.feed(enc(`${i}\n`));
    expect(d.series[0].values).toHaveLength(MAX_POINTS);
    expect(d.series[0].values[0]).toBe(50);
  });
  it('overlong line is flushed and parsing recovers', () => {
    const d = new PlotData();
    d.feed(enc('1'.repeat(200_000)));
    d.feed(enc('\n2\n'));
    expect(ys(d, 0).at(-1)).toBe(2);
  });
  it('1 MB throughput', () => {
    const d = new PlotData();
    const chunk = enc('12.5,-3,a:4\n'.repeat(1000));
    const t = performance.now();
    for (let i = 0; i < 90; i++) d.feed(chunk);
    expect(performance.now() - t).toBeLessThan(5000);
    expect(d.series.every((s) => s.values.length <= MAX_POINTS)).toBe(true);
  });
  it('pause freezes the view; clear resets', () => {
    const d = fed('1\n');
    d.setPaused(true);
    d.feed(enc('2\n'));
    expect(d.viewLen).toBe(1);
    d.clear();
    expect(d.series).toHaveLength(0);
    expect(d.paused).toBe(false);
  });
  it('data fed while paused appears after resume; CSV exports the frozen view', () => {
    const d = fed('1\n');
    d.setPaused(true);
    d.feed(enc('2\n3\n'));
    expect(d.yExtent()).toEqual([1, 1]);
    expect(d.toCsv().trim().split('\n')).toHaveLength(2);
    d.setPaused(false);
    expect(ys(d, 0)).toEqual([1, 2, 3]);
    expect(d.toCsv().trim().split('\n')).toHaveLength(4);
  });
  it('half line across a pause is kept', () => {
    const d = fed('1\n4');
    d.setPaused(true);
    d.feed(enc('2'));
    d.setPaused(false);
    d.feed(enc('\n'));
    expect(ys(d, 0)).toEqual([1, 42]);
  });
  it('overflow flag set beyond MAX_SERIES and cleared by clear', () => {
    const d = new PlotData();
    d.feed(enc(Array.from({ length: MAX_SERIES + 1 }, (_, i) => `s${i}:1,`).join('') + '\n'));
    expect(d.series).toHaveLength(MAX_SERIES);
    expect(d.overflowed).toBe(true);
    d.clear();
    expect(d.overflowed).toBe(false);
  });
  it('hidden series are excluded from the extent', () => {
    const d = fed('1,100\n2,200\n');
    expect(d.yExtent()).toEqual([1, 200]);
    d.series[1].visible = false;
    expect(d.yExtent()).toEqual([1, 2]);
    expect(new PlotData().yExtent()).toBeNull();
    expect(fed('nan\n').yExtent()).toBeNull();
  });
  it('CSV export', () => {
    const d = new PlotData();
    d.feed(enc('a:1,b:2\na:3\n'), 0.5);
    expect(d.toCsv()).toBe('sample,time_s,a,b\n0,0.500000,1,2\n1,0.500000,3,\n');
  });
});
