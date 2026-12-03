// "Check this" on Android (NORTH_STAR §A11 item 4). Copy into
// gen/android/app/src/main/java/press/daylight/app/ after
// `cargo tauri android init`; see README.md beside this file.
//
// Receives ACTION_SEND image/* and copies the ORIGINAL bytes from the
// content resolver — no Bitmap, no re-encode — into the share inbox:
//     <filesDir>/share-inbox/<uuid>.<ext>
//     <filesDir>/share-inbox/<uuid>.json   {"mime", "name", "ext"}, written last
// The app's Rust side (src-tauri/src/share.rs) finds it through
// DAYLIGHT_SHARE_INBOX, which `exportInboxPath` sets, and the frontend
// picks it up on start / resume (`pending_shared_media`), routes to /check,
// reads the bytes and deletes both files.
//
// No network. No analytics. SEAM: untested (docs/ARCHITECTURE.md §7 S-44).

package press.daylight.app

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.OpenableColumns
import android.system.Os
import android.webkit.MimeTypeMap
import org.json.JSONObject
import java.io.File
import java.util.UUID

object ShareIntake {
    /** Matches MAX_CHECK_BYTES in crates/daylight-app-core/src/check.rs. */
    private const val MAX_BYTES = 50L * 1024 * 1024

    private fun inbox(activity: Activity) = File(activity.filesDir, "share-inbox")

    /** Tell the Rust side where the inbox is. Call first thing in onCreate. */
    fun exportInboxPath(activity: Activity) {
        Os.setenv("DAYLIGHT_SHARE_INBOX", inbox(activity).absolutePath, true)
    }

    /**
     * If `intent` is an image share, copy the original file into the inbox
     * and return its id; otherwise null. Call from onCreate and onNewIntent.
     */
    fun handle(activity: Activity, intent: Intent?): String? {
        if (intent?.action != Intent.ACTION_SEND) return null
        if (intent.type?.startsWith("image/") != true) return null
        val uri: Uri = streamOf(intent) ?: return null
        // Consume the intent so a rotation / re-create does not copy it twice.
        intent.action = null

        val resolver = activity.contentResolver
        val mime = resolver.getType(uri) ?: intent.type ?: "application/octet-stream"
        var name = ""
        var size = -1L
        resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)
            ?.use { c ->
                if (c.moveToFirst()) {
                    val n = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    val s = c.getColumnIndex(OpenableColumns.SIZE)
                    if (n >= 0 && !c.isNull(n)) name = c.getString(n)
                    if (s >= 0 && !c.isNull(s)) size = c.getLong(s)
                }
            }
        if (size > MAX_BYTES) return null

        val ext = sanitize(
            MimeTypeMap.getSingleton().getExtensionFromMimeType(mime)
                ?: name.substringAfterLast('.', "")
        )
        val dir = inbox(activity).apply { mkdirs() }
        val id = UUID.randomUUID().toString()
        val bytesFile = File(dir, "$id.$ext")
        val metaFile = File(dir, "$id.json")
        return try {
            // A byte-for-byte copy with a hard cap (SIZE can be missing or wrong).
            resolver.openInputStream(uri)?.use { input ->
                bytesFile.outputStream().use { out ->
                    val buf = ByteArray(64 * 1024)
                    var total = 0L
                    while (true) {
                        val n = input.read(buf)
                        if (n < 0) break
                        total += n
                        if (total > MAX_BYTES) throw IllegalStateException("too large")
                        out.write(buf, 0, n)
                    }
                }
            } ?: return null
            val meta = JSONObject().put("mime", mime).put("name", name).put("ext", ext)
            val tmp = File(dir, "$id.json.tmp")
            tmp.writeText(meta.toString())
            if (!tmp.renameTo(metaFile)) throw IllegalStateException("rename")
            id
        } catch (e: Exception) {
            bytesFile.delete()
            metaFile.delete()
            File(dir, "$id.json.tmp").delete()
            null
        }
    }

    @Suppress("DEPRECATION")
    private fun streamOf(intent: Intent): Uri? =
        if (Build.VERSION.SDK_INT >= 33) intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
        else intent.getParcelableExtra(Intent.EXTRA_STREAM) as? Uri

    /** 1–10 ASCII alphanumerics, lowercased; "bin" otherwise (share.rs rule). */
    private fun sanitize(raw: String): String {
        val ext = raw.lowercase()
        return if (ext.length in 1..10 && ext.all { it in 'a'..'z' || it in '0'..'9' }) ext else "bin"
    }
}
