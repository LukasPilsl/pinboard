import { describe, expect, it } from 'vitest';
import { LineBuffer, MAX_POINTS, outgoingBytes, parseLine, PlotData } from './serial';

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
