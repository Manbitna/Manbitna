// Generated API client and models from specs/001-school-workspace-access/contracts/openapi.yaml
// (feature 001 T048; research R11).

plugins {
    kotlin("jvm")
    kotlin("plugin.serialization")
    id("org.openapi.generator")
}

java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}

kotlin {
    jvmToolchain(17)
}

val openApiSpec = rootProject.layout.projectDirectory
    .file("../specs/001-school-workspace-access/contracts/openapi.yaml")
val generatedOpenApiDir = layout.buildDirectory.dir("generated/openapi")

openApiGenerate {
    generatorName.set("kotlin")
    library.set("jvm-ktor")
    inputSpec.set(openApiSpec.asFile.absolutePath)
    outputDir.set(generatedOpenApiDir.get().asFile.absolutePath)
    packageName.set("com.manbitna.api.generated")
    configOptions.set(
        mapOf(
            "serializationLibrary" to "kotlinx_serialization",
            "dateLibrary" to "string",
            "enumPropertyNaming" to "UPPERCASE",
            "omitGradleWrapper" to "true",
        ),
    )
    globalProperties.set(
        mapOf(
            "models" to "",
            "modelDocs" to "false",
            "modelTests" to "false",
        ),
    )
}

dependencies {
    api("io.ktor:ktor-client-core:3.0.3")
    api("io.ktor:ktor-client-content-negotiation:3.0.3")
    api("io.ktor:ktor-serialization-kotlinx-json:3.0.3")
    api("org.jetbrains.kotlinx:kotlinx-serialization-json:1.7.3")
    api("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.9.0")

    testImplementation(kotlin("test"))
    testImplementation("io.ktor:ktor-client-mock:3.0.3")
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.9.0")
}

tasks.named("compileKotlin") {
    dependsOn(tasks.named("openApiGenerate"))
}
