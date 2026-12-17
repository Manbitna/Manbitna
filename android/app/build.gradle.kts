plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.ksp)
    alias(libs.plugins.kotlin.serialization)
    alias(libs.plugins.paparazzi)
    alias(libs.plugins.sentry.android.gradle)
}

fun firebaseOption(name: String): String {
    val value = providers.gradleProperty(name).orElse("").get()
    require(value.matches(Regex("[A-Za-z0-9_:-]*"))) { "Invalid Firebase configuration: $name" }
    return "\"$value\""
}

/** Empty unless the release job or a staging check passes `-PmanbitnaSentryDsn`; the demo build never reads it. */
fun sentryDsn(): String {
    val value = providers.gradleProperty("manbitnaSentryDsn").orElse("").get()
    require(value.matches(Regex("[A-Za-z0-9:/@._-]*"))) { "Invalid Sentry DSN" }
    return "\"$value\""
}

android {
    namespace = "com.manbitna.app"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.manbitna.app"
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        resourceConfigurations += listOf("ar", "fr", "en")
        buildConfigField("String", "API_BASE_URL", "\"https://manbitna.com/api/v1\"")
        buildConfigField("boolean", "INBOX_DEMO", "false")
        buildConfigField("String", "SENTRY_DSN", "\"\"")
    }

    buildTypes {
        debug {
            val apiUrl = (project.findProperty("manbitnaApiUrl") as String?)
                ?: "http://10.0.2.2:8787/api/v1"
            buildConfigField("String", "API_BASE_URL", "\"$apiUrl\"")
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
        }
        create("demo") {
            initWith(getByName("debug"))
            matchingFallbacks += "debug"
            applicationIdSuffix = ".demo"
            val demoUrl = providers.gradleProperty("manbitnaDemoApiUrl").orElse("http://10.0.2.2:8788/api/v1").get()
            buildConfigField("String", "API_BASE_URL", "\"$demoUrl\"")
            buildConfigField("boolean", "INBOX_DEMO", "true")
            buildConfigField("String", "SENTRY_DSN", "\"\"")
        }
        for (edition in listOf(getByName("debug"), getByName("release"))) {
            edition.buildConfigField("String", "FIREBASE_APP_ID", firebaseOption("manbitnaFirebaseAppId"))
            edition.buildConfigField("String", "FIREBASE_API_KEY", firebaseOption("manbitnaFirebaseApiKey"))
            edition.buildConfigField("String", "FIREBASE_PROJECT_ID", firebaseOption("manbitnaFirebaseProjectId"))
            edition.buildConfigField("String", "FIREBASE_SENDER_ID", firebaseOption("manbitnaFirebaseSenderId"))
            edition.buildConfigField("String", "SENTRY_DSN", sentryDsn())
        }
    }
    sourceSets["debug"].java.srcDir("src/product/java")
    sourceSets["release"].java.srcDir("src/product/java")

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    sourceSets {
        getByName("androidTest") {
            assets.srcDirs("../../tests/fixtures/attendance")
        }
        getByName("test") {
            resources.srcDirs("../../tests/fixtures/attendance")
        }
    }

    testOptions {
        unitTests {
            isIncludeAndroidResources = true
            isReturnDefaultValues = true
        }
    }
}

// FR-020: mapping upload only when a token is in the environment; nothing else the plugin does is wanted.
val sentryUpload = providers.environmentVariable("SENTRY_AUTH_TOKEN").isPresent
sentry {
    autoInstallation.enabled.set(false)
    tracingInstrumentation.enabled.set(false)
    includeSourceContext.set(false)
    includeDependenciesReport.set(false)
    telemetry.set(false)
    includeProguardMapping.set(sentryUpload)
    autoUploadProguardMapping.set(sentryUpload)
    ignoredVariants.set(setOf("debug", "demo"))
}

dependencies {
    implementation(project(":api"))
    implementation(libs.sentry.android.core)
    implementation(libs.ktor.client.okhttp)
    implementation(libs.androidx.camera.camera2)
    implementation(libs.androidx.camera.lifecycle)
    implementation(libs.androidx.camera.view)
    implementation(libs.play.services.mlkit.barcode)

    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.appcompat)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.room.runtime)
    implementation(libs.androidx.room.ktx)
    ksp(libs.androidx.room.compiler)
    implementation(libs.androidx.work.runtime.ktx)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.datastore.preferences)
    implementation(libs.kotlinx.coroutines.android)

    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.foundation)
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.ui.graphics)
    implementation(libs.androidx.compose.ui.tooling.preview)
    implementation(libs.androidx.compose.material3)

    debugImplementation(libs.androidx.compose.ui.tooling)
    debugImplementation(libs.androidx.compose.ui.test.manifest)
    debugImplementation(libs.firebase.messaging)
    releaseImplementation(libs.firebase.messaging)

    testImplementation(libs.junit)
    testImplementation(libs.robolectric)
    testImplementation(libs.androidx.room.testing)
    testImplementation(libs.androidx.work.testing)
    testImplementation(libs.kotlinx.coroutines.test)
    testImplementation(platform(libs.androidx.compose.bom))
    testImplementation(libs.androidx.compose.ui.test.junit4)
    testImplementation(libs.ktor.client.mock)

    androidTestImplementation(libs.androidx.test.ext.junit)
    androidTestImplementation(libs.androidx.work.testing)
    androidTestImplementation(platform(libs.androidx.compose.bom))
    androidTestImplementation(libs.androidx.compose.ui.test.junit4)
    androidTestImplementation(libs.ktor.client.mock)
}
