import { describe, expect, it } from 'vitest';
import { compareVersions } from './semver';

describe('compareVersions', () => {
  it('equal, newer, older', () => {
    expect(compareVersions('0.1.0', '0.1.0')).toBe(0);
    expect(compareVersions('v0.2.0', '0.1.9')).toBe(1);
    expect(compareVersions('0.1.9', '0.10.0')).toBe(-1);
    expect(compareVersions('1.0.0', '0.99.99')).toBe(1);
  });
  it('prerelease sorts below the release', () => {
    expect(compareVersions('0.1.0-pre', '0.1.0')).toBe(-1);
    expect(compareVersions('0.1.0', '0.1.0-rc.1')).toBe(1);
    expect(compareVersions('0.1.0-alpha.2', '0.1.0-alpha.10')).toBe(-1);
    expect(compareVersions('0.1.0-alpha', '0.1.0-alpha.1')).toBe(-1);
    expect(compareVersions('0.2.0-pre', '0.1.0')).toBe(1);
  });
  it('malformed is null', () => {
    for (const bad of ['', 'abc', '1.2', '1.2.x', '1.2.3.4']) expect(compareVersions(bad, '1.0.0')).toBeNull();
  });
});
