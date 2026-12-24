import java.util.Properties

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.kotlin.serialization)
    alias(libs.plugins.paparazzi)
}

// Your own values (application id prefix, signing): clients/android/config.properties, git-ignored
// (copy config.example.properties). Gradle -P flags win, e.g. -Pownwing.appIdPrefix=com.you.
// Without a prefix the build is the published app, app.ownwing (docs/releasing.md).
val config = Properties().apply {
    rootProject.file("config.properties").takeIf { it.exists() }?.inputStream()?.use { load(it) }
}
fun setting(key: String): String? = (findProperty(key) as String?) ?: config.getProperty(key)

android {
    namespace = "app.ownwing"
    compileSdk {
        version = release(37) { minorApiLevel = 1 }
    }

    defaultConfig {
        applicationId = setting("ownwing.appIdPrefix")?.let { "$it.ownwing" } ?: "app.ownwing"
        // Android's own apps sync through an account type of this app's own (src/main/res/xml/authenticator.xml)
        resValue("string", "sync_account_type", applicationId!!)
        // Android 8.0: adaptive icons, java.time, the keystore's AES-GCM
        minSdk = 26
        targetSdk = 35
        // the release workflow passes the tag's numbers; F-Droid reads these literals, which the
        // release commit sets to the tag's (docs/releasing.md)
        versionCode = (findProperty("ownwingVersionCode") as String?)?.toInt() ?: 300000
        versionName = (findProperty("ownwingVersionName") as String?) ?: "0.3.0"
    }

    signingConfigs {
        val store = setting("ownwing.signing.storeFile")
        if (store != null) {
            create("release") {
                storeFile = file(store)
                storePassword = setting("ownwing.signing.storePassword")
                keyAlias = setting("ownwing.signing.keyAlias")
                keyPassword = setting("ownwing.signing.keyPassword")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.findByName("release")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures {
        compose = true
        buildConfig = true
        resValues = true
    }
    // reproducible: no build time or VCS details baked in
    dependenciesInfo {
        includeInApk = false
        includeInBundle = false
    }
    testOptions {
        unitTests.all {
            // the contract tests read the fixtures where the iPhone's read them
            it.systemProperty("ownwing.contracts", rootProject.file("../../packages/contracts").absolutePath)
            // both are read from disk: without this Gradle answers from its cache when only they changed
            it.inputs.dir(rootProject.file("../../packages/contracts")).withPropertyName("contracts").withPathSensitivity(PathSensitivity.RELATIVE)
            it.inputs.files(layout.buildDirectory.file("listing/recording.json")).withPropertyName("listing").withPathSensitivity(PathSensitivity.NAME_ONLY)
        }
    }
    lint {
        abortOnError = true
        lintConfig = file("lint.xml")
        checkReleaseBuilds = false
        disable += setOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion", "OldTargetApi")
    }
}

// Material 3 Expressive's components are still marked experimental
kotlin {
    compilerOptions {
        freeCompilerArgs.addAll(
            "-opt-in=androidx.compose.material3.ExperimentalMaterial3ExpressiveApi",
            "-opt-in=androidx.compose.material3.ExperimentalMaterial3Api",
        )
    }
}

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.documentfile)
    implementation(libs.androidx.exifinterface)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.biometric)
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.ui.tooling.preview)
    implementation(libs.compose.material3)
    implementation(libs.compose.material3.adaptive.navigation.suite)
    implementation(libs.compose.material3.adaptive)
    implementation(libs.compose.material3.adaptive.layout)
    implementation(libs.compose.material3.adaptive.navigation)
    implementation(libs.androidx.graphics.shapes)
    implementation(libs.kotlinx.serialization.json)
    implementation(libs.kotlinx.coroutines.android)
    implementation(libs.okhttp)
    implementation(libs.androidx.work)
    implementation(libs.maplibre)
    // the adaptive `scanner` block: the camera (CameraX) and the barcode reader (ZXing, Apache 2.0); no ML Kit, no Play services
    implementation(libs.camera.core)
    implementation(libs.camera.camera2)
    implementation(libs.camera.lifecycle)
    implementation(libs.camera.view)
    implementation(libs.zxing.core)
    debugImplementation(libs.compose.ui.tooling)

    testImplementation(libs.junit)
    testImplementation(libs.icu4j)
    testImplementation(libs.kotlinx.coroutines.test)
    testImplementation(libs.okhttp.mockwebserver)
}
