import { describe, expect, it } from 'vitest';
import { checkForUpdate, isReleaseUrl, newestRelease } from './check';

const rel = (tag: string, extra: object = {}) => ({ tag_name: tag, html_url: `https://github.com/LukasPilsl/pinboard/releases/tag/${tag}`, ...extra });
const ok = (body: unknown) => (async () => new Response(JSON.stringify(body), { status: 200 })) as typeof fetch;

describe('newestRelease', () => {
  it('picks the newest by semver, includes pre-releases, skips drafts', () => {
    const n = newestRelease([rel('v0.1.0'), rel('v0.3.0', { draft: true }), rel('v0.2.0-pre', { prerelease: true }), rel('junk')]);
    expect(n?.version).toBe('0.2.0-pre');
  });
  it('empty or non-array list gives null', () => {
    expect(newestRelease([])).toBeNull();
    expect(newestRelease({ message: 'x' })).toBeNull();
  });
  it('replaces a foreign html_url with the repo tag page', () => {
    expect(newestRelease([{ tag_name: 'v1.0.0', html_url: 'https://evil.example/x' }])?.url).toBe('https://github.com/LukasPilsl/pinboard/releases/tag/v1.0.0');
  });
});

describe('isReleaseUrl', () => {
  it('accepts only the project repo over https', () => {
    expect(isReleaseUrl('https://github.com/LukasPilsl/pinboard/releases/tag/v1')).toBe(true);
    expect(isReleaseUrl('https://github.com/lukaspilsl/pinboard')).toBe(true);
    for (const u of ['http://github.com/LukasPilsl/pinboard', 'https://github.com/LukasPilsl/pinboard2', 'https://github.com.evil.io/LukasPilsl/pinboard', 'javascript:alert(1)', 'nope'])
      expect(isReleaseUrl(u)).toBe(false);
  });
});

describe('checkForUpdate', () => {
  it('newer release is an update', async () => {
    expect(await checkForUpdate('0.1.0', ok([rel('v0.2.0')]))).toEqual({ kind: 'update', version: '0.2.0', url: 'https://github.com/LukasPilsl/pinboard/releases/tag/v0.2.0' });
  });
  it('same or older is current', async () => {
    expect((await checkForUpdate('0.1.0', ok([rel('v0.1.0')]))).kind).toBe('current');
    expect((await checkForUpdate('0.2.0', ok([rel('v0.1.0')]))).kind).toBe('current');
  });
  it('0.1.0 release beats running 0.1.0-pre', async () => {
    expect((await checkForUpdate('0.1.0-pre', ok([rel('v0.1.0')]))).kind).toBe('update');
  });
  it('empty list, malformed body, network error, 403 are errors (silent)', async () => {
    expect((await checkForUpdate('0.1.0', ok([]))).kind).toBe('error');
    expect((await checkForUpdate('0.1.0', (async () => new Response('<html>', { status: 200 })) as typeof fetch)).kind).toBe('error');
    expect((await checkForUpdate('0.1.0', (async () => { throw new TypeError('offline'); }) as typeof fetch)).kind).toBe('error');
    expect((await checkForUpdate('0.1.0', (async () => new Response('{}', { status: 403 })) as typeof fetch)).kind).toBe('error');
  });
  it('aborts after the timeout', async () => {
    const hang = ((_u: string, init: RequestInit) => new Promise((_r, rej) => init.signal?.addEventListener('abort', () => rej(new Error('abort'))))) as unknown as typeof fetch;
    expect((await checkForUpdate('0.1.0', hang, 20)).kind).toBe('error');
  });
});
