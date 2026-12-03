// "Check this" — the Daylight Share Extension (NORTH_STAR §A11 item 4).
//
// A reader in Photos, Messages, Instagram or any app shares an image to
// Daylight. Browser extensions cannot see inside native apps; this can.
//
// What it does, and all it does:
//   1. Finds the first image attachment and loads the ORIGINAL file bytes
//      with `NSItemProvider.loadFileRepresentation(forTypeIdentifier:)`,
//      asking for the attachment's own registered type (public.heic,
//      public.jpeg, …), never for a UIImage. A UIImage round trip would
//      re-encode the file (HEIC → JPEG) and strip its C2PA manifest, and
//      the check would then report "no provenance" for a signed photo.
//   2. Copies those bytes, unchanged, into the App Group container:
//         <group.press.daylight.app>/Shared/inbox/<uuid>.<ext>
//         <group.press.daylight.app>/Shared/inbox/<uuid>.json
//      (`{"mime", "name", "ext"}`, written last so it marks a complete item).
//   3. Opens the app with `daylight://check?id=<uuid>` and completes.
//
// The app (src-tauri/src/share.rs) reads the item, deletes both files, and
// runs the same check as its Check screen. Items the app never opens are
// deleted after an hour.
//
// No network. No analytics. No logging of what was shared.
//
// Opening the containing app: `NSExtensionContext.open(_:)` only works for
// Today and iMessage extensions, not Share extensions. We walk the
// responder chain to the host `UIApplication` and call `open(_:)` on it
// (iOS 18+; on earlier iOS the `openURL:` selector). Apple does not
// document this for Share extensions, so it may stop working or draw App
// Review questions. It degrades safely: if the app does not open, the item
// waits in the inbox and the app picks it up the next time it comes to the
// foreground (`pending_shared_media`), and the extension says so.
//
// SEAM: untested on a device or simulator (docs/ARCHITECTURE.md §7 S-44).

import UIKit
import UniformTypeIdentifiers

final class ShareViewController: UIViewController {
    /// Shared with the app's entitlements and gen/apple/Sources/daylight-app/main.mm.
    static let appGroup = "group.press.daylight.app"
    /// Matches `MAX_CHECK_BYTES` in crates/daylight-app-core/src/check.rs.
    static let maxBytes = 50 * 1024 * 1024

    private let label = UILabel()
    private var started = false

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .systemBackground
        label.text = "Opening in Daylight…"
        label.textAlignment = .center
        label.numberOfLines = 0
        label.font = .preferredFont(forTextStyle: .body)
        label.textColor = .secondaryLabel
        label.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(label)
        NSLayoutConstraint.activate([
            label.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            label.centerYAnchor.constraint(equalTo: view.centerYAnchor),
            label.leadingAnchor.constraint(greaterThanOrEqualTo: view.layoutMarginsGuide.leadingAnchor),
            label.trailingAnchor.constraint(lessThanOrEqualTo: view.layoutMarginsGuide.trailingAnchor),
        ])
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        guard !started else { return }
        started = true
        guard let found = firstImage() else {
            finish(message: "Daylight can check images. Nothing to check here.")
            return
        }
        let (provider, type) = found
        provider.loadFileRepresentation(forTypeIdentifier: type.identifier) { [weak self] url, _ in
            // `url` is a temporary copy of the original file that is deleted
            // when this handler returns, so copy it synchronously here.
            let result = url.map { Self.store(file: $0, type: type, provider: provider) }
                ?? .failure(.unreadable)
            DispatchQueue.main.async { self?.handle(result) }
        }
    }

    // MARK: - Choosing the representation

    /// The first attachment that holds an image, with the type to load it as:
    /// the first registered type identifier that conforms to `public.image`.
    /// Senders list their original representation first (Photos: the HEIC
    /// or JPEG as stored); asking for exactly that type means the system
    /// hands over the file itself instead of converting it.
    private func firstImage() -> (NSItemProvider, UTType)? {
        let items = (extensionContext?.inputItems as? [NSExtensionItem]) ?? []
        for item in items {
            for provider in item.attachments ?? [] {
                for id in provider.registeredTypeIdentifiers {
                    if let type = UTType(id), type.conforms(to: .image) {
                        return (provider, type)
                    }
                }
            }
        }
        return nil
    }

    // MARK: - Writing to the App Group inbox

    enum ShareError: Error {
        case unreadable, tooLarge, noAppGroup, writeFailed
    }

    private static func store(file: URL, type: UTType, provider: NSItemProvider) -> Result<String, ShareError> {
        let fm = FileManager.default
        guard let group = fm.containerURL(forSecurityApplicationGroupIdentifier: appGroup) else {
            return .failure(.noAppGroup)
        }
        let size = (try? fm.attributesOfItem(atPath: file.path)[.size] as? NSNumber)?.intValue ?? -1
        guard size > 0 else { return .failure(.unreadable) }
        guard size <= maxBytes else { return .failure(.tooLarge) }

        let inbox = group.appendingPathComponent("Shared/inbox", isDirectory: true)
        let id = UUID().uuidString.lowercased()
        let ext = sanitizedExtension(type.preferredFilenameExtension ?? file.pathExtension)
        let bytesURL = inbox.appendingPathComponent("\(id).\(ext)")
        let metaURL = inbox.appendingPathComponent("\(id).json")
        do {
            try fm.createDirectory(at: inbox, withIntermediateDirectories: true)
            // A byte-for-byte copy. Nothing here decodes or re-encodes.
            try fm.copyItem(at: file, to: bytesURL)
            let meta: [String: String] = [
                "mime": type.preferredMIMEType ?? "application/octet-stream",
                "name": provider.suggestedName.map { "\($0).\(ext)" } ?? file.lastPathComponent,
                "ext": ext,
            ]
            let json = try JSONSerialization.data(withJSONObject: meta)
            try json.write(to: metaURL, options: .atomic)
            return .success(id)
        } catch {
            try? fm.removeItem(at: bytesURL)
            try? fm.removeItem(at: metaURL)
            return .failure(.writeFailed)
        }
    }

    /// 1–10 ASCII alphanumerics, lowercased; `bin` otherwise. The app
    /// refuses any other extension (src-tauri/src/share.rs).
    private static func sanitizedExtension(_ raw: String) -> String {
        let ext = raw.lowercased()
        let ok = (1...10).contains(ext.count) && ext.allSatisfy { $0.isASCII && ($0.isLetter || $0.isNumber) }
        return ok ? ext : "bin"
    }

    // MARK: - Handing over

    private func handle(_ result: Result<String, ShareError>) {
        switch result {
        case .success(let id):
            guard let url = URL(string: "daylight://check?id=\(id)") else { return finish(message: nil) }
            if openContainingApp(url) {
                finish(message: nil)
            } else {
                finish(message: "Saved for checking. Open Daylight to see the result.")
            }
        case .failure(.tooLarge):
            finish(message: "This file is larger than 50 MB, too large to check.")
        case .failure(.noAppGroup):
            finish(message: "Daylight could not open its shared folder. Reinstall Daylight and try again.")
        case .failure:
            finish(message: "Daylight could not read the original file.")
        }
    }

    /// Walk the responder chain to the host `UIApplication` and ask it to
    /// open `url`. See the file header for why this and not
    /// `extensionContext.open`.
    private func openContainingApp(_ url: URL) -> Bool {
        var responder: UIResponder? = self
        while let r = responder {
            if let app = r as? UIApplication {
                if #available(iOS 18.0, *) {
                    app.open(url, options: [:], completionHandler: nil)
                    return true
                }
                let selector = sel_registerName("openURL:")
                if app.responds(to: selector) {
                    _ = app.perform(selector, with: url)
                    return true
                }
                return false
            }
            responder = r.next
        }
        return false
    }

    private func finish(message: String?) {
        guard let message else {
            extensionContext?.completeRequest(returningItems: nil)
            return
        }
        label.text = message
        // Calm: leave the words up long enough to read, then close.
        DispatchQueue.main.asyncAfter(deadline: .now() + 2.5) { [weak self] in
            self?.extensionContext?.completeRequest(returningItems: nil)
        }
    }
}
