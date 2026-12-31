plugins {
    id("com.android.application") version "9.5.3" apply false
    // AGP 9's built-in Kotlin is 2.2.10; googleid 1.2.1 carries Kotlin 2.4 metadata, so the
    // newer Kotlin Gradle plugin is put on the build classpath here.
    id("org.jetbrains.kotlin.android") version "2.4.21" apply false
}
