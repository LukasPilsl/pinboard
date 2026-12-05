import { describe, expect, it } from 'vitest';
import { categoryLabel, orderCategories } from './paletteOrder';

describe('palette category order', () => {
  it('orders known categories by the explicit list regardless of input order', () => {
    const all = ['breadboard', 'power', 'ic', 'output', 'input', 'active', 'passive', 'wiring'];
    expect(orderCategories(all)).toEqual(['wiring', 'passive', 'active', 'input', 'output', 'ic', 'power', 'breadboard']);
  });
  it('puts unknown categories after the known ones, alphabetically, never dropping any', () => {
    expect(orderCategories(['zeta', 'breadboard', 'alpha', 'wiring', 'wiring'])).toEqual(['wiring', 'breadboard', 'alpha', 'zeta']);
  });
  it('labels friendly, with a capitalised fallback', () => {
    expect(categoryLabel('active')).toBe('Semiconductors');
    expect(categoryLabel('ic')).toBe('ICs');
    expect(categoryLabel('motors')).toBe('Motors');
  });
});
