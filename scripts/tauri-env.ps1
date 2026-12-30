param(
  [Parameter(Mandatory = $true)]
  [ValidateSet('dev', 'build', 'test', 'check')]
  [string]$Mode
)

$ErrorActionPreference = 'Stop'

# Prepend Cargo bin if not already on PATH
$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
if (Test-Path $cargoBin) {
  $env:PATH = "$cargoBin;$env:PATH"
}

# Locate MSVC BuildTools / Visual Studio linker if link.exe is not on PATH
if (-not (Get-Command link.exe -ErrorAction SilentlyContinue)) {
  $msvcDir = Get-ChildItem -Path @(
      "${env:ProgramFiles}\Microsoft Visual Studio\*\*\VC\Tools\MSVC\*",
      "${env:ProgramFiles(x86)}\Microsoft Visual Studio\*\*\VC\Tools\MSVC\*"
    ) -Directory -ErrorAction SilentlyContinue |
    Where-Object { Test-Path (Join-Path $_.FullName 'bin\Hostx64\x64\link.exe') } |
    Sort-Object FullName -Descending |
    Select-Object -First 1 -ExpandProperty FullName

  $sdkRoot = "${env:ProgramFiles(x86)}\Windows Kits\10"
  $sdkVer = $null
  if (Test-Path "$sdkRoot\Lib") {
    $sdkVer = (Get-ChildItem "$sdkRoot\Lib" -Directory | Sort-Object Name -Descending | Select-Object -First 1).Name
  }

  if ($msvcDir -and $sdkVer) {
    $env:PATH = "$msvcDir\bin\Hostx64\x64;$sdkRoot\bin\$sdkVer\x64;$env:PATH"
    $env:LIB = "$msvcDir\lib\x64;$sdkRoot\Lib\$sdkVer\um\x64;$sdkRoot\Lib\$sdkVer\ucrt\x64;$env:LIB"
    $env:INCLUDE = "$msvcDir\include;$sdkRoot\Include\$sdkVer\ucrt;$sdkRoot\Include\$sdkVer\um;$sdkRoot\Include\$sdkVer\shared;$env:INCLUDE"
  }
}

$repoRoot = Split-Path $PSScriptRoot -Parent
Set-Location $repoRoot

switch ($Mode) {
  'dev'   { npx tauri dev }
  'build' { npx tauri build }
  'test'  { Set-Location "$repoRoot\src-tauri"; cargo test -- --nocapture }
  'check' { Set-Location "$repoRoot\src-tauri"; cargo check }
}
exit $LASTEXITCODE
