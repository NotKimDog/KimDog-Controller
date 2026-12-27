plugins {
    alias(libs.plugins.android.application)
}

android {
    namespace = "com.kimdog_studios.kimdog_controller"
    compileSdk {
        version = release(37)
    }

    defaultConfig {
        applicationId = "com.kimdog_studios.kimdog_controller"
        minSdk = 24
        targetSdk = 37
        versionCode = 3
        versionName = "1.2"

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    // Set by scripts/android.mjs. Without it a release build is left unsigned.
    val keystore = System.getenv("KIMDOG_KEYSTORE")
    signingConfigs {
        if (keystore != null) {
            create("release") {
                storeFile = file(keystore)
                storePassword = System.getenv("KIMDOG_KEYSTORE_PASSWORD")
                keyAlias = "kimdog"
                keyPassword = System.getenv("KIMDOG_KEYSTORE_PASSWORD")
            }
        }
    }

    buildTypes {
        // Android runs a debuggable app without its optimiser, which an old tablet feels.
        // Build with -PdebugTools to attach a debugger.
        debug {
            isDebuggable = project.hasProperty("debugTools")
        }
        release {
            if (keystore != null) signingConfig = signingConfigs.getByName("release")
            optimization {
                enable = true
                packageScope = setOf("androidx.**", "kotlin.**", "kotlinx.**")
            }
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }
}

dependencies {
    implementation(libs.androidx.core)
    // Reads the pairing QR code from the camera.
    implementation("com.google.zxing:core:3.5.3")
    testImplementation(libs.junit)
    androidTestImplementation(libs.androidx.espresso.core)
    androidTestImplementation(libs.androidx.junit)
}
