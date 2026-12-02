import java.util.Properties
import org.gradle.api.tasks.Exec

plugins {
    alias(libs.plugins.android.application)
}

// リリース署名情報は keystore.properties（Git 管理外）から読み込む。
// ファイルが無い場合は署名なしでビルドされる（デバッグ・CI 検証用）。
val keystorePropertiesFile = rootProject.file("keystore.properties")
val hasReleaseSigning = keystorePropertiesFile.exists()
val keystoreProperties = Properties().apply {
    if (hasReleaseSigning) {
        keystorePropertiesFile.inputStream().use { load(it) }
    }
}

val androidSdk = System.getenv("ANDROID_HOME")
    ?: System.getenv("ANDROID_SDK_ROOT")
    ?: "${System.getProperty("user.home")}/Library/Android/sdk"
val ndkVersionUsed = "27.0.12077973"
val rustOutput = layout.projectDirectory.dir("src/main/jniLibs")
val rustBuild = tasks.register<Exec>("buildRust") {
    group = "rust"
    description = "Builds the Rust application core for all Android ABIs."
    workingDir(rootProject.projectDir)
    inputs.dir(rootProject.file("src"))
    inputs.file(rootProject.file("Cargo.toml"))
    inputs.file(rootProject.file("Cargo.lock"))
    inputs.file(rootProject.file(".cargo/config.toml"))
    outputs.dir(rustOutput)
    environment("ANDROID_NDK_HOME", "$androidSdk/ndk/$ndkVersionUsed")
    environment("ANDROID_HOME", androidSdk)
    val legacyMacSdk = "/Library/Developer/CommandLineTools/SDKs/MacOSX15.4.sdk"
    if (file(legacyMacSdk).exists()) {
        environment("SDKROOT", legacyMacSdk)
    }
    environment("MACOSX_DEPLOYMENT_TARGET", "11.0")
    environment("PATH", "${System.getProperty("user.home")}/.cargo/bin:${System.getenv("PATH")}")
    doFirst {
        delete(rustOutput)
    }
    commandLine(
        "${System.getProperty("user.home")}/.cargo/bin/cargo",
        "ndk",
        "-t", "arm64-v8a",
        "-t", "armeabi-v7a",
        "-t", "x86",
        "-t", "x86_64",
        "-o", rustOutput.asFile.absolutePath,
        "build",
        "--release"
    )
}
tasks.named("preBuild") {
    dependsOn(rustBuild)
}

android {
    namespace = "com.radian0523.kulms_plus_for_android"
    compileSdk = 36
    ndkVersion = ndkVersionUsed

    defaultConfig {
        applicationId = "com.radian0523.kulms_plus_for_android"
        minSdk = 26
        targetSdk = 36
        versionCode = 30
        versionName = "2.11.0"
    }

    signingConfigs {
        if (hasReleaseSigning) {
            create("release") {
                storeFile = file(keystoreProperties.getProperty("storeFile"))
                storePassword = keystoreProperties.getProperty("storePassword")
                keyAlias = keystoreProperties.getProperty("keyAlias")
                keyPassword = keystoreProperties.getProperty("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            if (hasReleaseSigning) {
                signingConfig = signingConfigs.getByName("release")
            }
            isMinifyEnabled = false
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    // AAPT はデフォルトで _ で始まるディレクトリ（_locales/ 等）を除外する。
    // kulms-extension/_locales/ を含めるため、_* パターンを除去。
    @Suppress("UnstableApiUsage")
    androidResources {
        ignoreAssetsPattern = "!.svn:!.git:!.ds_store:!*.scc:.*:CVS:thumbs.db:picasa.ini:*~" +
            ":!<dir>node_modules:!<dir>safari:!<dir>docs:!<dir>gas" +
            ":!*.zip:!*.md:!*.sh:!package.json:!bun.lock:!eslint.config.js"
    }

    sourceSets {
        getByName("main") {
            assets.srcDirs("src/main/assets", "../../kulms-extension")
        }
    }

    packaging {
        jniLibs {
            useLegacyPackaging = false
        }
    }
}

dependencies {
    implementation(libs.androidx.core)
    implementation(libs.androidx.activity)

    implementation(libs.androidx.camera.core)
    implementation(libs.androidx.camera.camera2)
    implementation(libs.androidx.camera.lifecycle)
    implementation(libs.androidx.camera.view)
    implementation(libs.mlkit.barcode.scanning)
}
