param(
  [ValidateSet('auto', 'dev', 'rebuild', 'shortcut', 'check', 'help')]
  [string]$Mode = 'auto',
  [switch]$SpawnConsoleOnBuild,
  [switch]$PauseOnError,
  [switch]$NoLaunch
)

$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path $PSScriptRoot -Parent
$releaseExe = Join-Path $repoRoot 'src-tauri\target\release\tf2-viewmodel-studio.exe'
$tauriEnvScript = Join-Path $PSScriptRoot 'tauri-env.ps1'
$batPath = Join-Path $repoRoot 'Launch TF2 Viewmodel Studio.bat'
$iconPath = Join-Path $repoRoot 'src-tauri\icons\icon.ico'

function Get-NewestSourceFile {
  $watchFiles = @(
    'index.html',
    'package.json',
    'package-lock.json',
    'tsconfig.json',
    'vite.config.ts',
    'src-tauri\Cargo.toml',
    'src-tauri\Cargo.lock',
    'src-tauri\build.rs',
    'src-tauri\tauri.conf.json',
    'src-tauri\rust-toolchain.toml'
  )

  $watchDirs = @(
    'src',
    'src-tauri\src',
    'src-tauri\capabilities',
    'src-tauri\icons'
  )

  $newest = $null

  foreach ($rel in $watchFiles) {
    $full = Join-Path $repoRoot $rel
    if (Test-Path -LiteralPath $full -PathType Leaf) {
      $item = Get-Item -LiteralPath $full
      if (-not $newest -or $item.LastWriteTimeUtc -gt $newest.LastWriteTimeUtc) {
        $newest = $item
      }
    }
  }

  foreach ($relDir in $watchDirs) {
    $fullDir = Join-Path $repoRoot $relDir
    if (Test-Path -LiteralPath $fullDir -PathType Container) {
      $candidate = Get-ChildItem -LiteralPath $fullDir -Recurse -File |
        Sort-Object LastWriteTimeUtc -Descending |
        Select-Object -First 1
      if ($candidate -and (-not $newest -or $candidate.LastWriteTimeUtc -gt $newest.LastWriteTimeUtc)) {
        $newest = $candidate
      }
    }
  }

  return $newest
}

function Get-BuildStatus {
  $newest = Get-NewestSourceFile
  if (-not (Test-Path -LiteralPath $releaseExe -PathType Leaf)) {
    return [PSCustomObject]@{
      NeedsBuild = $true
      Reason     = 'Release executable is missing'
      ExeTime    = $null
      NewestFile = $newest
    }
  }

  $exeItem = Get-Item -LiteralPath $releaseExe
  if ($newest -and $newest.LastWriteTimeUtc -gt $exeItem.LastWriteTimeUtc) {
    $relNewest = $newest.FullName.Substring($repoRoot.Length).TrimStart('\', '/')
    return [PSCustomObject]@{
      NeedsBuild = $true
      Reason     = "Source is newer than release build ($relNewest)"
      ExeTime    = $exeItem.LastWriteTime
      NewestFile = $newest
    }
  }

  return [PSCustomObject]@{
    NeedsBuild = $false
    Reason     = 'Release executable is up to date'
    ExeTime    = $exeItem.LastWriteTime
    NewestFile = $newest
  }
}

function Start-ReleaseApp {
  if (-not (Test-Path -LiteralPath $releaseExe -PathType Leaf)) {
    throw "Release executable not found: $releaseExe"
  }
  Start-Process -FilePath $releaseExe -WorkingDirectory $repoRoot | Out-Null
}

function Stop-RunningReleaseApp {
  $running = Get-Process -Name 'tf2-viewmodel-studio' -ErrorAction SilentlyContinue |
    Where-Object {
      try { $_.Path -eq $releaseExe } catch { $false }
    }
  if (-not $running) { return }

  Write-Host 'Closing running TF2 Viewmodel Studio instance before rebuilding...' -ForegroundColor Yellow
  foreach ($proc in $running) {
    try { [void]$proc.CloseMainWindow() } catch {}
  }
  $deadline = (Get-Date).AddSeconds(3)
  while ((Get-Date) -lt $deadline) {
    $still = $running | Where-Object { -not $_.HasExited }
    if (-not $still) { break }
    Start-Sleep -Milliseconds 150
  }
  foreach ($proc in ($running | Where-Object { -not $_.HasExited })) {
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
  }
  Start-Sleep -Milliseconds 250
}

function Invoke-ReleaseBuild {
  Stop-RunningReleaseApp
  Write-Host 'Building TF2 Viewmodel Studio (release)...' -ForegroundColor Cyan
  Write-Host 'First or full Rust build may take 1-3 minutes.'
  Write-Host ''

  & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $tauriEnvScript -Mode build
  if ($LASTEXITCODE -ne 0) {
    throw "Release build failed with exit code $LASTEXITCODE."
  }

  if (-not (Test-Path -LiteralPath $releaseExe -PathType Leaf)) {
    throw "Build finished, but executable was not found: $releaseExe"
  }
}

function New-AppShortcut {
  param(
    [Parameter(Mandatory = $true)]
    [string]$ShortcutPath,
    [Parameter(Mandatory = $true)]
    [object]$Shell
  )

  $parent = Split-Path $ShortcutPath -Parent
  if (-not (Test-Path -LiteralPath $parent)) {
    New-Item -ItemType Directory -Path $parent -Force | Out-Null
  }

  if (-not (Test-Path -LiteralPath $releaseExe -PathType Leaf)) {
    throw "Release executable not found: $releaseExe. Run 'Launch TF2 Viewmodel Studio.bat rebuild' first."
  }

  $shortcut = $Shell.CreateShortcut($ShortcutPath)
  $shortcut.TargetPath = $releaseExe
  $shortcut.Arguments = ''
  $shortcut.WorkingDirectory = $repoRoot
  $shortcut.WindowStyle = 1
  $shortcut.Description = 'TF2 Viewmodel Studio'
  if (Test-Path -LiteralPath $iconPath -PathType Leaf) {
    $shortcut.IconLocation = "$iconPath,0"
  }
  $shortcut.Save()
  Write-Host "Created shortcut: $ShortcutPath" -ForegroundColor Green
}

try {
  Set-Location $repoRoot

  switch ($Mode) {
    'help' {
      Write-Host 'TF2 Viewmodel Studio Launcher'
      Write-Host ''
      Write-Host 'Usage:'
      Write-Host '  "Launch TF2 Viewmodel Studio.bat"            Auto-check freshness, rebuild if needed, launch'
      Write-Host '  "Launch TF2 Viewmodel Studio.bat" dev        Start Tauri dev mode with hot reload'
      Write-Host '  "Launch TF2 Viewmodel Studio.bat" rebuild    Force release rebuild and launch'
      Write-Host '  "Launch TF2 Viewmodel Studio.bat" shortcut   Create direct Desktop & Start Menu shortcuts (no console)'
      Write-Host '  "Launch TF2 Viewmodel Studio.bat" check      Check whether release build is up to date'
      Write-Host '  "Launch TF2 Viewmodel Studio.bat" silent     Internal mode used by shortcuts'
      exit 0
    }

    'check' {
      $status = Get-BuildStatus
      Write-Host "Status : $($status.Reason)"
      if ($status.ExeTime) {
        Write-Host "Exe    : $($status.ExeTime.ToString('yyyy-MM-dd HH:mm:ss'))  ($releaseExe)"
      } else {
        Write-Host "Exe    : <missing>  ($releaseExe)"
      }
      if ($status.NewestFile) {
        $relNewest = $status.NewestFile.FullName.Substring($repoRoot.Length).TrimStart('\', '/')
        Write-Host "Source : $($status.NewestFile.LastWriteTime.ToString('yyyy-MM-dd HH:mm:ss'))  ($relNewest)"
      }
      if ($status.NeedsBuild) { exit 2 }
      exit 0
    }

    'dev' {
      Write-Host 'Starting TF2 Viewmodel Studio in dev mode...' -ForegroundColor Cyan
      & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $tauriEnvScript -Mode dev
      if ($LASTEXITCODE -ne 0) {
        throw "Dev mode exited with code $LASTEXITCODE."
      }
      exit 0
    }

    'rebuild' {
      Invoke-ReleaseBuild
      if (-not $NoLaunch) {
        Start-ReleaseApp
      }
      exit 0
    }

    'shortcut' {
      $shell = New-Object -ComObject WScript.Shell
      $desktopDir = [Environment]::GetFolderPath('Desktop')
      $programsDir = [Environment]::GetFolderPath('Programs')

      $targets = @(
        (Join-Path $desktopDir 'TF2 Viewmodel Studio.lnk'),
        (Join-Path $programsDir 'TF2 Viewmodel Studio.lnk')
      )

      foreach ($lnk in $targets) {
        New-AppShortcut -ShortcutPath $lnk -Shell $shell
      }
      exit 0
    }

    'auto' {
      $status = Get-BuildStatus
      if (-not $status.NeedsBuild) {
        if (-not $NoLaunch) {
          Start-ReleaseApp
        }
        exit 0
      }

      if ($SpawnConsoleOnBuild) {
        $argsList = @(
          '-NoProfile',
          '-ExecutionPolicy', 'Bypass',
          '-File', "`"$PSCommandPath`"",
          '-Mode', 'rebuild',
          '-PauseOnError'
        )
        Start-Process -FilePath 'powershell.exe' -ArgumentList $argsList -WorkingDirectory $repoRoot | Out-Null
        exit 0
      }

      Write-Host "[INFO] $($status.Reason)" -ForegroundColor Yellow
      Invoke-ReleaseBuild
      if (-not $NoLaunch) {
        Start-ReleaseApp
      }
      exit 0
    }
  }
}
catch {
  Write-Host ''
  Write-Host "[ERROR] $($_.Exception.Message)" -ForegroundColor Red
  if ($PauseOnError) {
    Write-Host ''
    Read-Host 'Press Enter to close'
  }
  exit 1
}
