import type { MediaView, Transform } from "../backend/Backend";

/** The capture tier in plain language (NORTH_STAR §A1). */
export function tierLabel(t: NonNullable<MediaView["tier"]>): string {
  switch (t) {
    case "apple_reference":
      return "Captured with Apple Reference Image";
    case "capture_c2pa":
      return "Signed by the camera itself";
    case "software_c2pa":
      return "Signed by the camera app";
  }
}

/** One declared transform, in plain words. */
export function transformLabel(t: Transform): string {
  switch (t.type) {
    case "crop":
      return `Cropped to ${t.region.w}×${t.region.h} at (${t.region.x}, ${t.region.y})`;
    case "resize":
      return `Resized to ${t.width}×${t.height}`;
    case "exposure":
      return `Exposure: ${t.note}`;
    case "redaction":
      return `Redacted ${t.regions.length} ${t.regions.length === 1 ? "region" : "regions"} (outlined on the reference)`;
    case "other":
      return t.note;
  }
}

/** Ledger event kinds, in plain words. */
export const LEDGER_LABEL: Record<string, string> = {
  published: "Published",
  correction: "Correction",
  update: "Update",
  retraction: "Retraction",
  rollback: "Rolled back",
  style: "Style edit",
  reference_withheld: "Original photo held back",
  reference_revealed: "Original photo made public",
  fork: "History split",
  time_conflict: "Dated before it was first seen",
  claim_flag: "Others say a photo or video is generated",
};
