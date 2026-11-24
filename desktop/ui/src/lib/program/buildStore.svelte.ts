// Verify/Upload state: folds `compile-event`s into Output lines, Problems and the setup help.
import { onCompileEvent, programBuild, toolchainStatus, type CompileEvent, type Diag, type SetupIssue, type SizeInfo, type ToolchainStatus } from './programApi';

export interface OutLine {
  text: string;
  kind: 'out' | 'err' | 'warn' | 'info' | 'ok';
}

/** Colour class for a compiler output line. */
export function lineKind(text: string, stream: 'stdout' | 'stderr' | null): OutLine['kind'] {
  if (/\b(error|fatal error):/i.test(text)) return 'err';
  if (/\bwarning:/i.test(text)) return 'warn';
  return stream === 'stderr' ? 'err' : 'out';
}

export function sizeLines(s: SizeInfo): string[] {
  const pct = (a: number, b: number) => (b ? Math.round((a / b) * 100) : 0);
  return [
    `Sketch uses ${s.program_bytes} bytes (${pct(s.program_bytes, s.max_program_bytes)}%) of program storage space. Maximum is ${s.max_program_bytes} bytes.`,
    `Global variables use ${s.data_bytes} bytes (${pct(s.data_bytes, s.max_data_bytes)}%) of dynamic memory. Maximum is ${s.max_data_bytes} bytes.`,
  ];
}

class BuildStore {
  lines = $state<OutLine[]>([]);
  diags = $state<Diag[]>([]);
  running = $state(false);
  status = $state<'idle' | 'compiling' | 'uploading' | 'done' | 'failed'>('idle');
  setup = $state<SetupIssue | null>(null);
  tool = $state<ToolchainStatus | null>(null);
  private started = false;
  private lastUpload = false;

  start() {
    if (this.started) return;
    this.started = true;
    onCompileEvent((e) => this.on(e));
  }

  push(text: string, kind: OutLine['kind'] = 'out') {
    this.lines.push({ text, kind });
  }

  clear() {
    this.lines = [];
  }

  on(e: CompileEvent) {
    if (e.kind === 'started') {
      this.running = true;
      this.status = e.upload ? 'uploading' : 'compiling';
      this.lines = [];
      this.diags = [];
      this.setup = null;
    } else if (e.kind === 'line') {
      this.push(e.text ?? '', lineKind(e.text ?? '', e.stream));
    } else {
      this.running = false;
      this.diags = e.diagnostics;
      if (e.size) sizeLines(e.size).forEach((l) => this.push(l, 'info'));
      if (e.ok) {
        this.status = 'done';
        this.push(e.uploaded ? 'Upload complete (virtual board, no serial port used).' : 'Done compiling.', 'ok');
      } else {
        this.status = 'failed';
        this.setup = e.setup;
        this.push(e.error ?? 'Compilation failed.', 'err');
      }
    }
  }

  /** Save-all is the caller's job (`beforeStart`). Refusals from the backend land in Output. */
  async run(upload: boolean, beforeStart: () => Promise<void>) {
    if (this.running) return;
    this.lastUpload = upload;
    this.running = true;
    try {
      await beforeStart();
      await programBuild(upload);
    } catch (err) {
      const msg = String(err);
      // Another build is still running in the backend: it will emit `finished`, so keep the
      // running state and the current output.
      if (msg.includes('already running')) {
        this.push(msg, 'info');
        return;
      }
      this.running = false;
      this.status = 'failed';
      this.lines = [];
      this.push(msg, 'err');
    }
  }

  async recheck(beforeStart: () => Promise<void>) {
    this.tool = await toolchainStatus();
    if (!this.tool.setup) await this.run(this.lastUpload, beforeStart);
    else this.setup = this.tool.setup;
  }
}

export const build = new BuildStore();
