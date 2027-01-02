# Builds dist/celadon-android.apk. Needs Rust with the target aarch64-linux-android, cargo-ndk, a JDK, and the Android SDK
# with its NDK, a platform and build-tools.
# -Abi x86_64: for an emulator. Signed with your debug key: an update only installs over an app signed with the same one.
param([string]$Abi = 'arm64-v8a')
$ErrorActionPreference = 'Stop'
$sdk = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { "$env:LOCALAPPDATA\Android\Sdk" }
function Get-Newest($dir) { (Get-ChildItem "$sdk\$dir" | Sort-Object { [version]($_.Name -replace '[^\d.]' -replace '^(\d+)$', '$1.0') } | Select-Object -Last 1).FullName }
function Assert-Ok { if ($LASTEXITCODE) { throw "The last step failed ($LASTEXITCODE)" } }
$tools = Get-Newest 'build-tools'
$jar = "$(Get-Newest 'platforms')\android.jar"
if (-not $env:ANDROID_NDK_HOME) { $env:ANDROID_NDK_HOME = Get-Newest 'ndk' }

Push-Location $PSScriptRoot
try {
    $out = 'target\apk'
    if (Test-Path $out) { Remove-Item -Recurse -Force $out }
    New-Item -ItemType Directory -Force "$out\classes", '..\dist' | Out-Null
    cargo ndk -t $Abi -P 30 -o "$out\lib" build --release --locked; Assert-Ok

    $version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "(\d+)\.(\d+)\.(\d+)"').Groups
    $code = [int]$version[1].Value * 10000 + [int]$version[2].Value * 100 + [int]$version[3].Value
    & "$tools\aapt2.exe" compile --dir res -o "$out\res.zip"; Assert-Ok
    & "$tools\aapt2.exe" link -o "$out\app.apk" -I $jar --manifest AndroidManifest.xml --version-code $code --version-name ($version[1..3].Value -join '.') "$out\res.zip"; Assert-Ok

    javac -Xlint:-options --release 11 -cp $jar -d "$out\classes" (Get-ChildItem java\*.java).FullName; Assert-Ok
    & "$tools\d8.bat" --release --min-api 30 --lib $jar --output $out (Get-ChildItem -Recurse "$out\classes" -Filter *.class).FullName; Assert-Ok

    Push-Location $out
    & "$tools\aapt.exe" add app.apk classes.dex "lib/$Abi/libceladon.so" | Out-Null; Assert-Ok
    Pop-Location

    $apk = if ($Abi -eq 'arm64-v8a') { '..\dist\celadon-android.apk' } else { "..\dist\celadon-android-$Abi.apk" }
    & "$tools\zipalign.exe" -f -P 16 4 "$out\app.apk" $apk; Assert-Ok
    & "$tools\apksigner.bat" sign --ks "$env:USERPROFILE\.android\debug.keystore" --ks-pass pass:android $apk; Assert-Ok
    Get-Item $apk
} finally { Pop-Location }
