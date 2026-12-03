/**
 * Reader routes for civic measures in any jurisdiction (ADR-0023 §6).
 *
 * A measure's route tail is its four id parts (Open Civic Data
 * division, body, session, the body's own id), each percent-encoded and
 * joined by "/". It mirrors `daylight_civic::MeasureId::route`; the core
 * parses it, so the reader never takes it apart.
 */

/** The sample bill's route tail (`daylight_app_core::civic::SAMPLE_MEASURE_ROUTE`). */
export const SAMPLE_MEASURE_ROUTE = "ocd-division%2Fcountry%3Aus/us-congress/119/HR%201";

/** `/measure/<route>`. */
export function measurePath(route: string): string {
  return `/measure/${route}`;
}

/**
 * Encode one id part the way the core does: letters, digits and `-_.~`
 * stay; every other UTF-8 byte becomes `%XX`.
 */
function encodePart(part: string): string {
  return encodeURIComponent(part).replace(/[!'()*]/g, (c) => `%${c.charCodeAt(0).toString(16).toUpperCase()}`);
}

/** The route tail for a measure's four parts. */
export function measureRoute(division: string, body: string, session: string, localId: string): string {
  return [division, body, session, localId].map(encodePart).join("/");
}

/**
 * An old US route id (`119-hr-1`) as a measure route tail, or `null` when
 * it isn't one. Used only to redirect `/bill/:id` links.
 */
export function legacyBillRoute(id: string): string | null {
  const m = /^(\d+)-([a-z]+)-(\d+)$/i.exec(id);
  if (!m) return null;
  return measureRoute("ocd-division/country:us", "us-congress", m[1], `${m[2].toUpperCase()} ${Number(m[3])}`);
}

/**
 * The route tail under `/measure/` in a pathname, still percent-encoded
 * (router params are decoded, which would turn the division's `%2F` back
 * into path separators).
 */
export function routeFromPathname(pathname: string): string {
  const prefix = "/measure/";
  const i = pathname.indexOf(prefix);
  return i < 0 ? "" : pathname.slice(i + prefix.length).replace(/\/+$/, "");
}
