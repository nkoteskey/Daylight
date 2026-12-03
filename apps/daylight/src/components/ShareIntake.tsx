import { useEffect } from "react";
import { useNavigate } from "react-router-dom";
import { useBackend } from "../backend";
import { isShareId } from "../lib/share";

/**
 * "Check this" (NORTH_STAR §A11 item 4). When another app shares an image
 * to Daylight, the native side drops the original file in the share inbox
 * and opens `daylight://check?id=<uuid>`. This routes the reader to the
 * Check screen with that id; the screen takes the bytes and runs the check.
 *
 * It asks for a waiting share on start as well as listening, because a
 * cold start can deliver the URL before the webview is listening, and
 * Android shares arrive with no URL at all. Renders nothing.
 */
export function ShareIntake() {
  const backend = useBackend();
  const navigate = useNavigate();

  useEffect(() => {
    let live = true;
    const open = (id: string) => {
      if (live && isShareId(id)) navigate(`/check?shared=${encodeURIComponent(id)}`);
    };
    backend
      .pendingSharedMedia()
      .then((id) => id && open(id))
      .catch(() => undefined);
    const off = backend.onSharedMedia(open);
    return () => {
      live = false;
      off();
    };
  }, [backend, navigate]);

  return null;
}
