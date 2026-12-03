import type { Attachment } from '../backend/Backend';

/** Reads a picked file once, into memory, so it can be sealed. No preview. */
export async function readAttachment(file: File): Promise<Attachment> {
  let buf: ArrayBuffer;
  if (typeof file.arrayBuffer === 'function') {
    buf = await file.arrayBuffer();
  } else {
    buf = await new Promise<ArrayBuffer>((resolve, reject) => {
      const r = new FileReader();
      r.onload = () => resolve(r.result as ArrayBuffer);
      r.onerror = () => reject(r.error ?? new Error('read failed'));
      r.readAsArrayBuffer(file);
    });
  }
  return { name: file.name, mime: file.type || 'application/octet-stream', bytes: new Uint8Array(buf) };
}

export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}
