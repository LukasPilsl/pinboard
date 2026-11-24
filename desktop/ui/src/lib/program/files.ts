// Project source files. Tauri: project_list_sources / source_read / source_write. Browser mode: an in-memory project.
import { inTauri, projectListSources, sourceRead, sourceWrite } from '../api';
import { browserMock } from './programApi';

export const SOURCE_EXT = ['.ino', '.c', '.h', '.cpp'];

const DEFAULTS: Record<string, string> = {
  'Blinky.ino': `#include "Utils.h"

#define LED_PIN 13

void setup() {
  pinMode(LED_PIN, OUTPUT);
  Serial.begin(9600);
}

void loop() {
  // Blink the on-board LED and report the half-period
  digitalWrite(LED_PIN, HIGH);
  delay(blinkDelay(250));
  digitalWrite(LED_PIN, LOW);
  delay(blinkDelay(250));
  Serial.println(millis());
}
`,
  'Utils.h': `#ifndef UTILS_H
#define UTILS_H

int blinkDelay(int base);

#endif
`,
  'Utils.c': `#include "Utils.h"

int blinkDelay(int base) {
  return base * 2;
}
`,
};

let mem: Record<string, string> | null = null;
const memory = () => (mem ??= { ...(browserMock().files ?? DEFAULTS) });

export async function listSources(): Promise<string[]> {
  return inTauri() ? projectListSources() : Object.keys(memory());
}
export async function readSource(path: string): Promise<string> {
  return inTauri() ? sourceRead(path) : (memory()[path] ?? '');
}
export async function writeSource(path: string, text: string): Promise<void> {
  if (inTauri()) return sourceWrite(path, text);
  memory()[path] = text;
}

/** Valid new-file names: a base name with one of the source extensions, no path separators. */
export function validNewName(name: string, existing: string[]): string | null {
  const n = name.trim();
  if (!/^[A-Za-z0-9_.-]+$/.test(n) || n.startsWith('.')) return 'Use letters, digits, _ - . only.';
  if (!SOURCE_EXT.some((e) => n.toLowerCase().endsWith(e))) return 'Use .ino, .c, .h or .cpp.';
  if (existing.some((e) => e.toLowerCase() === n.toLowerCase())) return 'A file with that name exists.';
  return null;
}

export function languageFor(path: string): 'c' | 'cpp' {
  return path.toLowerCase().endsWith('.c') || path.toLowerCase().endsWith('.h') ? 'c' : 'cpp';
}
