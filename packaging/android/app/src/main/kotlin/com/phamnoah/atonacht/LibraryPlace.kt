package com.phamnoah.atonacht

import android.content.Context
import java.io.File

/**
 * Where Atonacht's top-level folders live on this phone (docs/design/android.md): `<files>/Documents`,
 * private to Atonacht, which the system's Files app and other apps' pickers reach through
 * AtonachtDocumentsProvider (「Atonacht」 in their sidebars). The Rust side asks `documentsDir` at start
 * (src/android.rs) and keeps every top-level folder in it.
 */
object LibraryPlace {
    fun documents(c: Context): File = File(c.filesDir, "Documents")
}
