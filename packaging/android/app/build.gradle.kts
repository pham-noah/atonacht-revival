// The Android app: a thin host (AtonachtActivity, vendor/gpui_android's GpuiActivity) around the
// Rust library packaging/android/build-rust-win.sh (build-rust.sh on macOS) puts in jniLibs.
// Version from the root Cargo.toml. There are no accounts: the base's sign-in dependencies and its
// Google client id went with the cloud in the milestone-1 prune.
plugins { id("com.android.application") }

val cargoVersion: String = rootDir.resolve("../../Cargo.toml").readLines()
    .first { it.startsWith("version = ") }.substringAfter('"').substringBefore('"')
// 0.2.3 -> 2003; a release candidate's suffix ignored. The fork's first release shipped
// versionName 0.2.3 (code 2003) under tag v0.1.0, and the code version then went back to
// the fork's own 0.1.x — the floor keeps versionCode monotonic so an update installs over it.
val versionNumber = cargoVersion.substringBefore('-').split('.').map { it.toInt() }.let { (a, b, c) -> a * 1_000_000 + b * 1_000 + c }
val versionCodeValue = maxOf(versionNumber, 2_003_001)

android {
    namespace = "com.phamnoah.atonacht"
    compileSdk = 36
    ndkVersion = "27.1.12297006"
    defaultConfig {
        applicationId = "com.phamnoah.atonacht"
        minSdk = 29
        targetSdk = 36
        versionCode = versionCodeValue
        versionName = cargoVersion
        // Only the ABIs build-rust-win.sh (build-rust.sh on macOS) has produced a library for: an
        // APK carrying an ABI it has no libatonacht.so for crashes on first launch (mergeNativeLibs
        // picks the filter's ABIs, and the installer refuses an APK without the device's).
        ndk { abiFilters += listOf("arm64-v8a") }
    }
    signingConfigs {
        create("release") {
            System.getenv("ATONACHT_ANDROID_KEYSTORE")?.let { storeFile = file(it) }
            storePassword = System.getenv("ATONACHT_ANDROID_KEYSTORE_PASSWORD")
            keyAlias = System.getenv("ATONACHT_ANDROID_KEY_ALIAS") ?: "atonacht"
            keyPassword = System.getenv("ATONACHT_ANDROID_KEYSTORE_PASSWORD")
        }
    }
    buildTypes {
        release {
            isMinifyEnabled = false
            if (System.getenv("ATONACHT_ANDROID_KEYSTORE") != null) signingConfig = signingConfigs.getByName("release")
        }
    }
    sourceSets["main"].kotlin.srcDir("../../../vendor/gpui_android/android/src/main/kotlin")
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    packaging { jniLibs.useLegacyPackaging = false }
    lint { abortOnError = false; checkReleaseBuilds = false }
}

dependencies {
    // FileProvider: a document handed to another app through the share sheet.
    implementation("androidx.core:core:1.17.0")
    // Sign in with Google through the system's account sheet (Credential Manager).
    implementation("androidx.credentials:credentials:1.6.0")
    implementation("androidx.credentials:credentials-play-services-auth:1.6.0")
    implementation("com.google.android.libraries.identity.googleid:googleid:1.2.1")
    // End-to-end encryption's recovery key, brought back on a new phone on the same Google account (BlockStore.kt).
    implementation("com.google.android.gms:play-services-auth-blockstore:16.4.0")
    // 扫码 when pairing a device: Google's code scanner, no camera permission (AtonachtActivity.scanQr).
    implementation("com.google.android.gms:play-services-code-scanner:16.1.0")
}
