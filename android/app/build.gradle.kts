plugins {
    id("com.android.application")
}

// The page that installs the app opens it by a link with this number: an older app has no such link, and is replaced.
val page = providers.fileContents(rootProject.layout.projectDirectory.file("../docs/phone/install.js")).asText
val number = page.map { Regex("""const APP = (\d+);""").find(it)!!.groupValues[1].toInt() }.get()

android {
    namespace = "local.draken.phone"
    compileSdk = 36

    defaultConfig {
        applicationId = "local.draken.phone"
        minSdk = 30
        targetSdk = 36
        versionCode = number
        versionName = "0.$number"
        manifestPlaceholders["link"] = "draken$number"
    }

    // The key of the operator lies outside of the project. Without it the release form is built and not signed.
    val keys = providers.environmentVariable("DRAKEN_KEYS").orNull
    if (keys != null) {
        signingConfigs.create("operator") {
            storeFile = file(keys)
            storePassword = providers.environmentVariable("DRAKEN_KEYS_WORD").get()
            keyAlias = "draken"
            keyPassword = storePassword
        }
        buildTypes.getByName("release").signingConfig = signingConfigs.getByName("operator")
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    // The log of Android is not there in the tests, and says nothing.
    testOptions.unitTests.isReturnDefaultValues = true

    lint {
        warningsAsErrors = true
        abortOnError = true
        // The versions are written down here and in gradle/verification-metadata.xml, and changed by hand.
        disable += setOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion", "OldTargetApi")
    }
}

kotlin {
    compilerOptions {
        allWarningsAsErrors = true
    }
}

dependencies {
    implementation("com.google.zxing:core:3.5.4")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20260814")
}
