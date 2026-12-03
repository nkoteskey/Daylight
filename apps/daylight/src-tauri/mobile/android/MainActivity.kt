// Merge into the generated
// gen/android/app/src/main/java/press/daylight/app/MainActivity.kt after
// `cargo tauri android init` (keep whatever else the generator put there).
// See README.md beside this file.

package press.daylight.app

import android.content.Intent
import android.os.Bundle

class MainActivity : TauriActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        // Before the Rust side can ask where the share inbox is.
        ShareIntake.exportInboxPath(this)
        ShareIntake.handle(this, intent)
        super.onCreate(savedInstanceState)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        // The app was already running: copy now; the webview asks for
        // pending shares when it hears `daylight://resumed`.
        ShareIntake.handle(this, intent)
    }
}
