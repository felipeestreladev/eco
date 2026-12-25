# Builds the APK: app\build\outputs\apk\release\app-release.apk
# Usage: .\build.ps1          (tests + release APK)
#        .\build.ps1 <tasks>  (any Gradle tasks)
# Keeps SDK and caches on D: when that folder exists and nothing else was configured.
$defaults = @{
    GRADLE_USER_HOME  = 'D:\Dev\gradle'
    ANDROID_HOME      = 'D:\Dev\android-sdk'
    ANDROID_USER_HOME = 'D:\Dev\gradle\android'
}
foreach ($name in $defaults.Keys) {
    if (-not [Environment]::GetEnvironmentVariable($name) -and (Test-Path $defaults[$name])) {
        [Environment]::SetEnvironmentVariable($name, $defaults[$name])
    }
}

# @() keeps a list even with a single task; without it the name would be split into letters.
$tasks = @(if ($args.Count) { $args } else { ':app:testDebugUnitTest', ':app:assembleRelease' })
& "$PSScriptRoot\gradlew.bat" -p $PSScriptRoot @tasks --console=plain
exit $LASTEXITCODE
