import java.awt.Color as AwtColor
import java.awt.image.BufferedImage
import java.io.ByteArrayOutputStream
import javax.imageio.ImageIO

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

/** 034 R1: a Gradle property, else the environment variable. Values never come from the repository. */
fun uploadValue(property: String, env: String): String? =
    providers.gradleProperty(property).orElse(providers.environmentVariable(env)).orNull?.takeIf { it.isNotBlank() }

// 034 FR-001, FR-002: all four set → upload-signed; none → unsigned bundle; some → stop naming the missing ones.
val uploadSigning = linkedMapOf(
    "manbitnaUploadStoreFile" to uploadValue("manbitnaUploadStoreFile", "MANBITNA_UPLOAD_STORE_FILE"),
    "manbitnaUploadStorePassword" to uploadValue("manbitnaUploadStorePassword", "MANBITNA_UPLOAD_STORE_PASSWORD"),
    "manbitnaUploadKeyAlias" to uploadValue("manbitnaUploadKeyAlias", "MANBITNA_UPLOAD_KEY_ALIAS"),
    "manbitnaUploadKeyPassword" to uploadValue("manbitnaUploadKeyPassword", "MANBITNA_UPLOAD_KEY_PASSWORD"),
)
val missingUpload = uploadSigning.filterValues { it == null }.keys
if (missingUpload.isNotEmpty() && missingUpload.size < uploadSigning.size) {
    throw GradleException("Upload signing is incomplete; missing: ${missingUpload.joinToString()}")
}
val uploadSigned = missingUpload.isEmpty()

// 034 FR-003, FR-004: CI passes an increasing code; local builds keep 1 / 0.1.0.
val releaseVersionCode = providers.gradleProperty("manbitnaVersionCode").orElse("1").get().toIntOrNull()
    ?.takeIf { it > 0 } ?: throw GradleException("manbitnaVersionCode must be a positive integer")
val releaseVersionName = providers.gradleProperty("manbitnaVersionName").orElse("0.1.0").get()
if (gradle.startParameter.taskNames.any { it.contains("Release") }) {
    println("Manbitna release: versionCode=$releaseVersionCode versionName=$releaseVersionName signed=${if (uploadSigned) "yes" else "no"}")
}

android {
    namespace = "com.manbitna.app"
    compileSdk = 36

    signingConfigs {
        if (uploadSigned) {
            create("upload") {
                storeFile = file(uploadSigning.getValue("manbitnaUploadStoreFile")!!)
                storePassword = uploadSigning.getValue("manbitnaUploadStorePassword")
                keyAlias = uploadSigning.getValue("manbitnaUploadKeyAlias")
                keyPassword = uploadSigning.getValue("manbitnaUploadKeyPassword")
            }
        }
    }

    defaultConfig {
        applicationId = "com.manbitna.app"
        minSdk = 26
        targetSdk = 36
        versionCode = releaseVersionCode
        versionName = releaseVersionName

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
            // Never the debug key (FR-002): unsigned when the upload values are absent.
            signingConfig = if (uploadSigned) signingConfigs.getByName("upload") else null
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
            // 034 StoreListingTest reads these; without them a stale listing hits the build cache.
            all {
                it.inputs.dir(rootProject.file("fastlane/metadata/android")).withPropertyName("storeListing")
                it.inputs.dir(rootProject.file("../brand/export/play")).withPropertyName("playArtwork")
            }
        }
    }
}

// shortcut: Paparazzi 1.3.5 crashes on the API 36 android.jar, so unit tests run against API 35 (platform 35 must be
// installed); drop this block when Paparazzi 2 is stable. The app itself is compiled and shipped on API 36.
val unitTestAndroidJar: Configuration by configurations.creating {
    isCanBeConsumed = false
    attributes {
        attribute(Attribute.of("artifactType", String::class.java), "android-mockable-jar")
        attribute(Attribute.of("returnDefaultValues", Boolean::class.javaObjectType), true)
    }
}
dependencies { unitTestAndroidJar(files(android.sdkDirectory.resolve("platforms/android-35/android.jar"))) }
afterEvaluate {
    tasks.withType<app.cash.paparazzi.gradle.PrepareResourcesTask>().configureEach { targetSdkVersion.set("35") }
    tasks.withType<Test>().configureEach {
        classpath = classpath.filter { it.name != "android.jar" } + unitTestAndroidJar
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

// 034 R11: lay the store artwork out for Google Play (fastlane `supply` layout). The screenshots
// are the full-size StoreShotsTest goldens; the icon and feature graphic are the 009 exports.
// Google Play takes screenshots and the feature graphic only without alpha, so those are flattened.
val storeLocales = mapOf("ar" to "ar", "fr" to "fr-FR", "en" to "en-US")
val storeShot = Regex("""^com\.manbitna\.app\.store_StoreShotsTest_\w+_store_(\d+)_([a-z-]+)_(ar|fr|en)\.png$""")

/** Every listing image and the bytes it must hold, computed from the goldens and the 009 exports. */
fun storeListingFiles(): Map<File, ByteArray> {
    fun opaque(source: File): ByteArray {
        val image = ImageIO.read(source)
        val rgb = BufferedImage(image.width, image.height, BufferedImage.TYPE_INT_RGB)
        rgb.createGraphics().apply { drawImage(image, 0, 0, AwtColor.WHITE, null); dispose() }
        return ByteArrayOutputStream().also { ImageIO.write(rgb, "png", it) }.toByteArray()
    }
    val listing = rootProject.file("fastlane/metadata/android")
    val play = rootProject.file("../brand/export/play")
    val files = linkedMapOf<File, ByteArray>()
    val feature = opaque(play.resolve("feature-1024x500.png"))
    for (loc in storeLocales.values) {
        files[listing.resolve("$loc/images/icon.png")] = play.resolve("icon-512.png").readBytes()
        files[listing.resolve("$loc/images/featureGraphic.png")] = feature
    }
    file("src/test/snapshots/images").listFiles().orEmpty().sortedBy { it.name }.forEach { f ->
        storeShot.matchEntire(f.name)?.destructured?.let { (n, id, lang) ->
            files[listing.resolve("${storeLocales.getValue(lang)}/images/phoneScreenshots/${n}_$id.png")] = opaque(f)
        }
    }
    if (files.keys.none { it.parentFile.name == "phoneScreenshots" }) throw GradleException("No StoreShotsTest goldens; run recordPaparazziDebug first")
    return files
}

tasks.register("syncStoreListing") {
    group = "manbitna"
    description = "Writes the store screenshots and the 009 Play artwork into fastlane/metadata/android"
    doLast {
        val files = storeListingFiles()
        storeLocales.values.forEach { rootProject.file("fastlane/metadata/android/$it/images/phoneScreenshots").deleteRecursively() }
        files.forEach { (file, bytes) -> file.parentFile.mkdirs(); file.writeBytes(bytes) }
        println("syncStoreListing: ${files.size} images")
    }
}

// Run in CI: fails when the listing images are not what syncStoreListing would write.
tasks.register("verifyStoreListing") {
    group = "verification"
    description = "Fails when fastlane/metadata/android images are stale"
    doLast {
        val stale = storeListingFiles().filter { (file, bytes) -> !file.isFile || !file.readBytes().contentEquals(bytes) }.keys
        if (stale.isNotEmpty()) throw GradleException("Stale store listing images (run :app:syncStoreListing):\n  " + stale.joinToString("\n  "))
    }
}
