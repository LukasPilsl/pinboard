import { describe, expect, it } from 'vitest';
import { reduce, viewFor } from './enableState';

describe('program enable state machine', () => {
  it('first visit: greyed with dialog, no switch', () => {
    expect(viewFor(null)).toEqual({ greyed: true, dialog: true, showSwitch: false, showEnableBanner: false });
  });
  it('enabled: live view with switch', () => {
    expect(viewFor(true)).toEqual({ greyed: false, dialog: false, showSwitch: true, showEnableBanner: false });
  });
  it('disabled: greyed with Enable banner and switch', () => {
    expect(viewFor(false)).toEqual({ greyed: true, dialog: false, showSwitch: true, showEnableBanner: true });
  });
  it('Enable persists true', () => {
    expect(reduce(null, 'enable')).toEqual({ enabled: true, leave: false, persist: true });
  });
  it('Keep disabled stores false and returns to Build', () => {
    expect(reduce(null, 'keep-disabled')).toEqual({ enabled: false, leave: true, persist: false });
  });
  it('toggle flips and persists, but is inert while unasked', () => {
    expect(reduce(true, 'toggle')).toMatchObject({ enabled: false, persist: false, leave: false });
    expect(reduce(false, 'toggle')).toMatchObject({ enabled: true, persist: true });
    expect(reduce(null, 'toggle')).toMatchObject({ enabled: null, persist: undefined });
  });
});
