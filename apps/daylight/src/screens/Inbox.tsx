import { useState } from "react";
import { useNavigate, useParams } from "react-router-dom";
import { formatDateTime } from "@daylight/ui";
import { useBackend } from "../backend";
import type { ExportedBundle, MediaView } from "../backend/Backend";
import { Dialog } from "../components/Dialog";
import { PanicButton } from "../components/PanicButton";
import { useAsync } from "../components/useAsync";
import { useWhoami } from "../components/Shell";

/**
 * Source channels (PRODUCT_PLAN §2.3). Everything arrives sealed to the
 * identity KEM key and lives only in the local history scope. Per channel:
 * read, reply, burn, export. PANIC is one gesture, confirmed once.
 */
/** Channel states and filters as shown (docs/PLAIN_WORDS.md). */
const STATE_LABEL = { all: "All", new: "New", open: "Open", closed: "Closed", burned: "Burned" } as const;

/** What the attachment's capture record (C2PA manifest) showed, in words. */
const MANIFEST_LABEL: Record<MediaView["manifest"], string> = {
  none: "no capture record",
  present: "capture record attached, not checked yet",
  verified: "capture record checked",
  failed: "capture record didn't pass its check",
};

function stateLabel(state: string): string {
  return (STATE_LABEL as Record<string, string>)[state] ?? state.charAt(0).toUpperCase() + state.slice(1);
}

export function Inbox() {
  const backend = useBackend();
  const nav = useNavigate();
  const { reload: reloadWhoami } = useWhoami();
  const { channelId } = useParams();
  const { data: channels, reload } = useAsync(() => backend.listInbox(), []);
  const { data: sub, reload: reloadSub } = useAsync(() => (channelId ? backend.openSubmission(channelId) : Promise.resolve(undefined)), [channelId]);
  const [reply, setReply] = useState("");
  const [burning, setBurning] = useState(false);
  const [exported, setExported] = useState<ExportedBundle | null>(null);
  const [filter, setFilter] = useState<"all" | "new" | "open" | "closed" | "burned">("all");

  const shown = (channels ?? []).filter((c) => filter === "all" || c.state === filter);

  const send = async () => {
    if (!channelId || !reply.trim()) return;
    await backend.replyChannel(channelId, reply.trim());
    setReply("");
    reloadSub();
    reload();
  };

  const burn = async () => {
    if (!channelId) return;
    await backend.burnChannel(channelId);
    setBurning(false);
    reload();
    reloadSub();
  };

  return (
    <div className="page">
      <div className="page__head">
        <div className="dl-eyebrow">Inbox</div>
        <h1 className="page__title">{channels ? `${channels.length} ${channels.length === 1 ? "channel" : "channels"} from sources` : "Channels from sources"}</h1>
        <p>Messages from sources are locked to your key. Only your own devices can open them, and they're kept only on your devices. Each source shows under a random name the network gives them, like silver-dawn-91; Daylight never records who they are. Burning a channel deletes it from your devices and cuts it off. Nothing here is ever published.</p>
      </div>
      <div className="inbox">
        <div className="stack stack--tight">
          <div className="row" role="group" aria-label="Filter channels">
            {(["all", "new", "open", "closed", "burned"] as const).map((f) => (
              <button key={f} type="button" className="dl-btn" aria-pressed={filter === f} onClick={() => setFilter(f)}>
                {STATE_LABEL[f]}
                {f !== "all" && channels ? ` · ${channels.filter((c) => c.state === f).length}` : ""}
              </button>
            ))}
          </div>
          <ul className="channels">
            {shown.map((c) => (
              <li key={c.id}>
                <button type="button" className={"channel" + (c.state === "closed" || c.state === "burned" ? " channel--dim" : "")} aria-current={c.id === channelId ? "true" : undefined} onClick={() => nav(`/inbox/${c.id}`)}>
                  <span className="channel__handle">
                    {c.handle}
                    <span className="dl-label"> · {stateLabel(c.state)}{c.unread ? ` · ${c.unread} new` : ""}</span>
                  </span>
                  <span className="channel__subject">{c.subject}</span>
                  <span className="dl-small dl-muted">
                    {c.transport === "dead_drop" ? "One-way drop" : "Two-way channel"} · {formatDateTime(c.lastAt)}
                  </span>
                </button>
              </li>
            ))}
          </ul>
          <PanicButton onDone={() => { reload(); reloadWhoami(); }} />
        </div>

        <div className="stack">
          {!channelId && <p className="dl-muted">Choose a channel to read it. Your phone shows subject lines and whether each channel is still open; reading, replying and burning happen here.</p>}
          {sub && (
            <>
              <div className="row row--between">
                <div>
                  <div className="dl-small dl-muted">From <span className="dl-mono">{sub.channel.handle}</span></div>
                  <div style={{ fontSize: 20 }}>{sub.channel.subject}</div>
                </div>
                <div className="row">
                  <button type="button" className="dl-btn" onClick={async () => setExported(await backend.exportChannel(sub.channel.id))}>
                    Save an encrypted copy
                  </button>
                  <button type="button" className="dl-btn dl-btn--amber" disabled={sub.channel.state === "burned"} onClick={() => setBurning(true)}>
                    Burn
                  </button>
                </div>
              </div>
              {exported && (
                <div className="stack stack--tight">
                  <p className="dl-small dl-muted">Saved as {exported.fileName}. Only your key can open it.</p>
                  <details className="article__tech">
                    <summary>Technical details</summary>
                    <div className="dl-mono dl-muted">File fingerprint (BLAKE3) {exported.hash.slice(0, 16)}</div>
                  </details>
                </div>
              )}
              <div className="notice">{sub.transportNote}</div>
              <div className="messages" aria-label="Messages">
                {sub.messages.length === 0 && <p className="dl-small dl-muted">{sub.channel.state === "burned" ? "Burned. Nothing from this channel is left on your devices." : "No messages yet."}</p>}
                {sub.messages.map((m) => (
                  <div key={m.id} className={"message" + (m.from === "reporter" ? " message--reporter" : "")}>
                    <div className="dl-label">
                      {m.from === "source" ? sub.channel.handle : "You"} · {formatDateTime(m.at)}
                    </div>
                    <div>{m.text}</div>
                    {m.attachments.map((a) => (
                      <div key={a.ref} className="dl-small dl-muted">
                        <span className="dl-mono">{a.name}</span> · {Math.round(a.bytes / 1024)} KB · {MANIFEST_LABEL[a.manifest] ?? a.manifest} · hidden file details (like location) removed on the source's device
                      </div>
                    ))}
                  </div>
                ))}
              </div>
              {sub.channel.transport === "continuation" && sub.channel.state !== "burned" && (
                <div className="stack stack--tight">
                  <textarea className="dl-textarea" style={{ minHeight: 90 }} value={reply} onChange={(e) => setReply(e.target.value)} aria-label="Reply" placeholder="Write a reply to this source." />
                  <div className="row">
                    <button type="button" className="dl-btn dl-btn--primary" onClick={send} disabled={!reply.trim()}>
                      Send encrypted
                    </button>
                  </div>
                </div>
              )}
              {sub.channel.transport === "dead_drop" && <p className="dl-small dl-muted">One-way drop: the source left no way to reply. They can open a two-way channel later if they choose.</p>}
            </>
          )}
        </div>
      </div>

      {burning && sub && (
        <Dialog title="Burn this channel?" onClose={() => setBurning(false)}>
          <p className="dl-small">Deletes this channel from every one of your devices and cuts it off for good. Daylight doesn't tell the source, and nothing is published. This can't be undone.</p>
          <div className="row">
            <button type="button" className="dl-btn dl-btn--primary" onClick={burn}>
              Burn
            </button>
            <button type="button" className="dl-btn dl-btn--quiet" onClick={() => setBurning(false)}>
              Cancel
            </button>
          </div>
        </Dialog>
      )}
    </div>
  );
}
