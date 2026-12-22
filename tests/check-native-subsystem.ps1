# Run from the checkout with a Windows build of javawc-cli.
param([string]$Cli = "target\debug\javawc-cli.exe")
$ErrorActionPreference = "Stop"
$work = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid()))
try {
    $source = Join-Path $work "Probe.java"
    Set-Content -Encoding Ascii $source 'public class Probe { public static void main(String[] args) {} }'
    javac --release 8 -d $work $source
    if ($LASTEXITCODE) { throw "javac failed" }
    $jar = Join-Path $work "probe.jar"
    jar cfe $jar Probe -C $work Probe.class
    if ($LASTEXITCODE) { throw "jar failed" }

    # Reuse both paths to catch leakage of the launcher setting between builds.
    $wasm = Join-Path $work "probe.wasm"
    $exe = Join-Path $work "probe.exe"
    foreach ($desktop in @($true, $false)) {
        $options = @()
        if ($desktop) { $options += "--desktop" }
        & $Cli wasm @options $jar -o $wasm
        if ($LASTEXITCODE) { throw "wasm failed" }
        & $Cli native $wasm
        if ($LASTEXITCODE) { throw "native failed" }
        $bytes = [IO.File]::ReadAllBytes($exe)
        $pe = [BitConverter]::ToInt32($bytes, 0x3c)
        # Subsystem is 68 bytes into the optional header for PE32 and PE32+.
        $subsystem = [BitConverter]::ToUInt16($bytes, $pe + 24 + 68)
        $expected = if ($desktop) { 2 } else { 3 }
        if ($subsystem -ne $expected) { throw "Expected subsystem $expected, got $subsystem" }
        Write-Output "PASS desktop=$desktop subsystem=$subsystem"
    }
} finally {
    Remove-Item -Recurse -Force -LiteralPath $work.FullName
}
