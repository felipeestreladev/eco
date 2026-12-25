buildscript {
    dependencies {
        // AGP 9 already compiles Kotlin; this only pins the compiler version.
        classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.5.0")
    }
}

plugins {
    id("com.android.application") version "9.5.3" apply false
}
