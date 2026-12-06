// The OwnWing Android app (docs/android.md, tools/agent/trees/android.md). Free dependencies only:
// no Google Play services, so it builds for F-Droid and GitHub releases alike.
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}
rootProject.name = "OwnWing"
include(":app")
