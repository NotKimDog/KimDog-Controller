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
        versionCode = 2
        versionName = "1.1"

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    buildTypes {
        // Android runs a debuggable app without its optimiser, which an old tablet feels.
        // Build with -PdebugTools to attach a debugger.
        debug {
            isDebuggable = project.hasProperty("debugTools")
        }
        release {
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
    testImplementation(libs.junit)
    androidTestImplementation(libs.androidx.espresso.core)
    androidTestImplementation(libs.androidx.junit)
}
