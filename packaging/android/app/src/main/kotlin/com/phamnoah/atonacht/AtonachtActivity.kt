package com.phamnoah.atonacht

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ApplicationInfo
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.view.inputmethod.EditorInfo
import android.webkit.MimeTypeMap
import androidx.core.app.ActivityCompat
import androidx.core.content.FileProvider
import org.holool.gpui.GpuiActivity
import java.io.File

/**
 * Atonacht's Activity: GPUI draws the whole app (vendor/gpui_android's GpuiActivity hosts it); this
 * adds what the Rust side asks the system for (src/android.rs): the device's name, a debug build's
 * launch variables, and the system's spell checker. There is no sign-in and no network callback:
 * the revival has no accounts and no cloud, so the account sheet and the `online` bridge the base
 * shipped are gone with them (the Rust exports they called went in the milestone-1 prune).
 */
class AtonachtActivity : GpuiActivity() {
    override fun nativeLibraryName() = "atonacht"

    private val debuggable get() = applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (debuggable) registerReceiver(testIme, IntentFilter(TEST_IME), Context.RECEIVER_EXPORTED)
        if (savedInstanceState == null) takeNote(intent)
        // Android 13+ drops a notification nobody was asked about; the first reminder asks.
        if (Build.VERSION.SDK_INT >= 33 &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            ActivityCompat.requestPermissions(this, arrayOf(Manifest.permission.POST_NOTIFICATIONS), 1)
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        takeNote(intent)
        wake()
    }

    override fun onDestroy() {
        if (debuggable) runCatching { unregisterReceiver(testIme) }
        super.onDestroy()
    }

    /**
     * A debug build's stand-in input method for automated tests (docs/testing/android-e2e.md):
     * `adb shell am broadcast -a com.phamnoah.atonacht.TEST_IME --es op compose --es text 你好` calls
     * the focused view's InputConnection as a keyboard would (compose, commit, finish, delete,
     * action), where an emulator has no Chinese input method that works.
     */
    private val testIme = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            val ic = window.decorView.findFocus()?.onCreateInputConnection(EditorInfo()) ?: return
            val text = intent.getStringExtra("text") ?: ""
            when (intent.getStringExtra("op")) {
                "compose" -> ic.setComposingText(text, 1)
                "commit" -> ic.commitText(text, 1)
                "finish" -> ic.finishComposingText()
                "delete" -> ic.deleteSurroundingText(text.toIntOrNull() ?: 1, 0)
                "action" -> ic.performEditorAction(EditorInfo.IME_ACTION_UNSPECIFIED)
            }
        }
    }

    /** "Pixel 9", "Xiaomi 14": what other devices' conflict copies and the device list call this one. */
    fun deviceName(): String {
        val maker = Build.MANUFACTURER.replaceFirstChar { it.uppercase() }
        val model = Build.MODEL
        return if (model.startsWith(maker, ignoreCase = true)) model else "$maker $model"
    }

    /** A debug build's `--es env "KEY=value\n…"` (automated runs: staging and its test sign-in); never a release's. */
    fun launchEnv(): String? = if (debuggable) intent?.getStringExtra("env") else null

    /** 拼写检查 (Spelling.kt): whether the system's spell checker is on, and a paragraph's misspellings. */
    fun spellAvailable(): Boolean = Spelling.available(applicationContext)
    fun spellCheck(text: String): Array<String> = Spelling.check(applicationContext, text)

    /** The note a tapped notification offered, waiting for the Rust side to take it. */
    @Volatile private var clickedNote: String? = null
    private fun takeNote(intent: Intent?) { intent?.getStringExtra("note")?.let { clickedNote = it } }

    /** src/android.rs calls this once a second: the note of the notification tapped since then. */
    fun takeClickedNote(): String? = clickedNote.also { clickedNote = null }

    /**
     * A system notification from the Rust side (src/notify.rs): a reminder that fired, a sync
     * message. Tapping it brings the app forward with the note, which `takeClickedNote` hands back
     * and the app opens. Called from a native thread, so everything here returns to the main looper.
     */
    fun notify(title: String, body: String, note: String?) {
        runOnUiThread {
            runCatching {
                if (Build.VERSION.SDK_INT >= 33 &&
                    checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
                    ActivityCompat.requestPermissions(this, arrayOf(Manifest.permission.POST_NOTIFICATIONS), 1)
                    return@runCatching
                }
                val nm = getSystemService(NotificationManager::class.java)
                nm.createNotificationChannel(
                    NotificationChannel(CHANNEL, "Reminders", NotificationManager.IMPORTANCE_DEFAULT)
                        .apply { description = "A reminder that came due, or something sync had to say" }
                )
                val open = Intent(this, AtonachtActivity::class.java)
                    .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP)
                    .putExtra("note", note)
                val tap = PendingIntent.getActivity(
                    this, note?.hashCode() ?: 0, open,
                    PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
                )
                val n = Notification.Builder(this, CHANNEL)
                    .setSmallIcon(applicationInfo.icon)
                    .setContentTitle(title)
                    .setContentText(body)
                    .setStyle(Notification.BigTextStyle().bigText(body))
                    .setContentIntent(tap)
                    .setAutoCancel(true)
                    .build()
                nm.notify(nextId.getAndIncrement(), n)
            }.onFailure { android.util.Log.w("Atonacht", "notification failed: $it") }
        }
    }
    private val nextId = java.util.concurrent.atomic.AtomicInteger(1)

    /** 分享…: a document (or an export) to the system's share sheet. */
    override fun openWithSystem(path: String) {
        runOnUiThread {
            runCatching {
                val file = File(path)
                val uri = FileProvider.getUriForFile(this, "$packageName.files", file)
                val type = when (file.extension.lowercase()) {
                    "xml" -> "application/xml"; "md" -> "text/markdown"
                    else -> MimeTypeMap.getSingleton().getMimeTypeFromExtension(file.extension.lowercase()) ?: "application/octet-stream"
                }
                val send = Intent(Intent.ACTION_SEND).setType(type).putExtra(Intent.EXTRA_STREAM, uri)
                    .putExtra(Intent.EXTRA_TITLE, file.name).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                startActivity(Intent.createChooser(send, null))
            }.onFailure { android.util.Log.w("Atonacht", "share failed: $it") }
        }
    }
}

private const val TEST_IME = "com.phamnoah.atonacht.TEST_IME"
private const val CHANNEL = "reminders"

