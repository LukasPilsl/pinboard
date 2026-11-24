import { describe, expect, it } from 'vitest';
import { validateName, validateForm, previewPath, projectNameOf } from './validate';
import { initialDoc, isDirty, reduceDoc, saveAction, windowTitle } from './docState';
import { forget, mergeRecents, touch } from './recents';
import { fromProject } from './fromProject';
import { toProject } from '../circuit/wires';

describe('name validation', () => {
  it('accepts backend-legal names', () => {
    for (const n of ['Blinky', 'a', 'my_project-2', 'x'.repeat(63)]) expect(validateName(n)).toBeNull();
  });
  it('rejects illegal names with a message', () => {
    expect(validateName('')).toMatch(/Enter a name/);
    expect(validateName('x'.repeat(64))).toMatch(/63/);
    expect(validateName('my project')).toMatch(/letters, digits/i);
    expect(validateName('über')).not.toBeNull();
    expect(validateName('-lead')).toMatch(/start with -/);
    expect(validateName('CON')).toMatch(/reserved/);
    expect(validateName('lpt3')).toMatch(/reserved/);
  });
  it('form reports name before location', () => {
    expect(validateForm({ name: 'a b', location: '' })?.field).toBe('name');
    expect(validateForm({ name: 'ab', location: ' ' })?.field).toBe('location');
    expect(validateForm({ name: 'ab', location: '/x' })).toBeNull();
  });
  it('previews the created path', () => {
    expect(previewPath('/home/me/', 'Blinky')).toBe('/home/me/Blinky/Blinky.pinboard');
    expect(previewPath('C:\\Users\\me', 'B')).toBe('C:\\Users\\me\\B\\B.pinboard');
    expect(projectNameOf('/a/B/B.pinboard')).toBe('B');
  });
});

describe('dirty / save state machine', () => {
  const loaded = reduceDoc(initialDoc, { type: 'loaded', json: '{}', scratch: true });
  it('fresh scratch is clean and Save asks for a location', () => {
    expect(isDirty(loaded)).toBe(false);
    expect(saveAction(loaded)).toBe('dialog');
  });
  it('edit marks dirty, edit back clears it', () => {
    const e = reduceDoc(loaded, { type: 'edited', json: '{"a":1}' });
    expect(isDirty(e)).toBe(true);
    expect(windowTitle('Untitled', e)).toBe('• Untitled — Pinboard');
    expect(isDirty(reduceDoc(e, { type: 'edited', json: '{}' }))).toBe(false);
  });
  it('save clears dirty and later saves write directly', () => {
    const s = reduceDoc(reduceDoc(loaded, { type: 'edited', json: '{"a":1}' }), { type: 'saved' });
    expect(isDirty(s)).toBe(false);
    expect(s.scratch).toBe(false);
    expect(saveAction(s)).toBe('write');
    expect(windowTitle('Blinky', s)).toBe('Blinky — Pinboard');
  });
});

describe('recents', () => {
  it('merges, flags missing and sorts newest first', () => {
    const local = [
      { path: '/a/A/A.pinboard', controller: 'uno', openedAt: 5 },
      { path: '/b/B/B.pinboard', controller: 'mega2560', openedAt: 9 },
    ];
    const r = mergeRecents(local, ['/a/A/A.pinboard', '/c/C/C.pinboard']);
    expect(r.map((x) => [x.name, x.missing])).toEqual([['B', true], ['A', false], ['C', false]]);
  });
  it('touch moves to front without duplicates; forget removes', () => {
    const l = touch([{ path: 'a', controller: '', openedAt: 1 }, { path: 'b', controller: '', openedAt: 2 }], { path: 'b', controller: '', openedAt: 3 });
    expect(l.map((x) => x.path)).toEqual(['b', 'a']);
    expect(forget(l, 'a').map((x) => x.path)).toEqual(['b']);
  });
});

describe('fromProject', () => {
  it('round-trips toProject', () => {
    const input = {
      board: 'uno',
      bbs: [{ id: 1, preset: 'half', x: 3, y: 4, rot: 1 }],
      parts: [{ id: 'led1', component: 'led', bb: 1, hole: 'a5', rot: 2, props: { color: 'red' } }],
      wires: [{ id: 'w1', a: { kind: 'board' as const, pin: '5V' }, b: { kind: 'hole' as const, bb: 1, hole: 'T+0' }, color: 'red' as const, via: [], mid: null }],
    };
    const p = toProject(input);
    const l = fromProject(p);
    expect(l.bbs).toEqual(input.bbs);
    expect(l.parts).toEqual(input.parts);
    expect(l.wires[0].a).toEqual(input.wires[0].a);
    expect(l.wires[0].b).toEqual(input.wires[0].b);
    expect(l.wires[0].color).toBe('red');
    expect(JSON.stringify(toProject({ ...l }))).toBe(JSON.stringify(p));
  });
  it('empty schematic gives an empty circuit', () => {
    expect(fromProject({}).parts).toEqual([]);
  });
});
