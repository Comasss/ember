<#
.SYNOPSIS
Fast build, hot-reload, and live debug CLI for Ember on Desktop Phoenix (Windows).

.EXAMPLE
.\scripts\dev.ps1                     # dev-fast build, copy plugins, restart Discord through the injector
.\scripts\dev.ps1 -Release            # The same with a release build
.\scripts\dev.ps1 -SkipBuild          # Copy plugins and restart Discord (no Rust compile)
.\scripts\dev.ps1 -HotReload call-timer   # Bundle and hot-reload one plugin through the debug shell (<0.5s)
.\scripts\dev.ps1 -Logs               # Print live logs from 127.0.0.1:4242
.\scripts\dev.ps1 -Events MESSAGE     # Gateway events, Discord's API requests and native hook hits
.\scripts\dev.ps1 -Eval "phoenix.native.strings('MESSAGE_CREATE')"
.\scripts\dev.ps1 -Test               # Run fast desktop Rust unit tests (phoenix-ui-desktop, phoenix-wire)
.\scripts\dev.ps1 -Sigscan strings "some text"   # Offline Discord.exe lookups: check, strings, refs, dis
#>
[CmdletBinding()]
param(
   [switch]$Release,
   [switch]$SkipBuild,
   [switch]$NoLaunch,
   [switch]$Test,
   # Ember is desktop only now; accepted so older commands keep working.
   [switch]$Desktop,
   [string]$HotReload,
   [string]$Eval,
   [switch]$Logs,
   [switch]$Health,
   [switch]$ResetOnboarding,
   [switch]$Events,
   [switch]$Clear,
   [switch]$Sigscan,
   [Parameter(Position = 0)]
   [string]$Arg,
   [Parameter(Position = 1, ValueFromRemainingArguments = $true)]
   [string[]]$Rest
)

$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$TargetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "E:\phoenix-build\target" }
# Ember's home, as the loader picks it: plugins, launcher.conf and the debug shell's token.
$EmberHome = if ($env:PHOENIX_HOME) { $env:PHOENIX_HOME } else { Join-Path $env:LOCALAPPDATA "Ember" }

function Find-Esbuild {
   if ($env:ESBUILD -and (Test-Path $env:ESBUILD)) { return $env:ESBUILD }
   $candidates = @(
      "$env:APPDATA\npm\node_modules\wrangler\node_modules\@esbuild\win32-x64\esbuild.exe",
      "$env:APPDATA\npm\node_modules\esbuild\esbuild.exe"
   )
   foreach ($c in $candidates) {
      if (Test-Path $c) { return $c }
   }
   $cmd = Get-Command esbuild -ErrorAction SilentlyContinue
   if ($cmd) { return $cmd.Source }
   throw "esbuild not found; set `$env:ESBUILD"
}

# The shell is always on, so it wants the per-start token the loader writes
# beside its plugins.
function Get-DebugHeaders {
   $tokenFile = Join-Path $EmberHome "debug-shell-token"
   if (-not (Test-Path $tokenFile)) { return @{} }
   @{ "X-Ember-Token" = (Get-Content $tokenFile -Raw).Trim() }
}

# Whether $dir holds Phoenix's executable. Electron Discord shares its names
# but keeps its media engine under modules, and Squirrel's stub sits beside
# Update.exe.
function Test-Phoenix([string]$dir) {
   ((Test-Path (Join-Path $dir "discord_media.exe")) -or (Test-Path (Join-Path $dir "discord-packaging.json"))) -and
      -not (Test-Path (Join-Path $dir "Update.exe"))
}

# The Discord Phoenix the injector starts, picked as it does: EMBER_DISCORD,
# else the install the launcher saved, else the official installer's, else the
# newest build of a Discord Stable, PTB or Canary install.
function Get-Phoenix {
   $local = $env:LOCALAPPDATA
   $saved = Join-Path $local "Ember\discord.txt"
   $dirs = if ($env:EMBER_DISCORD) {
      @($env:EMBER_DISCORD)
   } else {
      @(if (Test-Path $saved) { (Get-Content $saved -Raw).Trim() }) +
         @("DiscordPhoenix", "Discord", "DiscordPTB", "DiscordCanary" | ForEach-Object { Join-Path $local $_ })
   }
   foreach ($dir in $dirs | Where-Object { $_ }) {
      $app = @((Join-Path $dir "app"), $dir) | Where-Object { Test-Phoenix $_ } | Select-Object -First 1
      if (-not $app -and (Test-Path (Join-Path $dir "Update.exe"))) {
         $app = Get-ChildItem $dir -Directory -Filter "phoenix-*" -ErrorAction SilentlyContinue |
            Where-Object { $_.Name -match '^phoenix-\d+(\.\d+){1,3}$' -and (Test-Phoenix $_.FullName) } |
            Sort-Object { [version]$_.Name.Substring(8) } |
            Select-Object -Last 1 -ExpandProperty FullName
      }
      if (-not $app) { continue }
      $root = Split-Path $app -Parent
      $channel = (Split-Path $app -Leaf) -like "phoenix-*" -and (Test-Path (Join-Path $root "Update.exe"))

      $exe = $null
      $packaging = Join-Path $app "discord-packaging.json"
      if (Test-Path $packaging) {
         $named = (Get-Content $packaging -Raw | ConvertFrom-Json).runtime_executable
         if ($named -and (Test-Path (Join-Path $app $named))) { $exe = Join-Path $app $named }
      }
      if (-not $exe) {
         # Package 2.0.2 renamed the executable and Canary packages name it
         # DiscordCanary; the newest one wins when several are there.
         # FileVersionRaw has 16-bit parts (2.0.100825 reads 2.0.35289.0), so
         # the FileVersion string decides when it parses.
         $exe = Get-Item (Join-Path $app "*") -Include Discord.exe, DiscordDevelopment.exe, DiscordCanary.exe, DiscordPTB.exe |
            Sort-Object {
               $parsed = $null
               $text = "$($_.VersionInfo.FileVersion)".Trim() -split '\s+' | Select-Object -First 1
               if ([version]::TryParse($text, [ref]$parsed)) { $parsed } else { $_.VersionInfo.FileVersionRaw }
            }, Name | Select-Object -Last 1 -ExpandProperty FullName
      }
      return [pscustomobject]@{
         App     = $app
         Exe     = $exe
         # Any build of a channel install, so a Discord still running an
         # older build stops too, and Electron Discord beside it keeps running.
         Under   = if ($channel) { Join-Path $root "phoenix-" } else { "$app\" }
         # The channel install rather than its build, so the injector starts
         # the newest. None for the official install, which the injector
         # finds by itself.
         Discord = if ($channel) { $root } elseif ($app -ne (Join-Path $local "DiscordPhoenix\app")) { $app }
      }
   }
   throw "No Discord Phoenix install found$(if ($env:EMBER_DISCORD) { " in $env:EMBER_DISCORD" }). Set EMBER_DISCORD to the folder it is installed in."
}

function Stop-Phoenix($phoenix) {
   Get-Process Discord, DiscordDevelopment, DiscordCanary, DiscordPTB -ErrorAction SilentlyContinue |
      Where-Object { $_.Path -and $_.Path.StartsWith($phoenix.Under, [StringComparison]::OrdinalIgnoreCase) } |
      Stop-Process -Force
   Start-Sleep -Milliseconds 500
}

function Invoke-DebugGet([string]$Path) {
   Invoke-RestMethod -Uri "http://127.0.0.1:4242$Path" -Headers (Get-DebugHeaders)
}

function Invoke-DebugPost([string]$Path, [string]$Body = "", [string]$ContentType = "text/plain") {
   Invoke-RestMethod -Uri "http://127.0.0.1:4242$Path" -Method Post -Body $Body -ContentType $ContentType -Headers (Get-DebugHeaders)
}

# Fast host unit tests
if ($Test) {
   Push-Location $RepoRoot
   try {
      $env:CARGO_TARGET_DIR = $TargetDir
      cargo +stable-x86_64-pc-windows-gnu test -p phoenix-ui-desktop -p phoenix-wire
      exit $LASTEXITCODE
   } finally {
      Pop-Location
   }
}

# Remote debug shell commands
if ($Clear) {
   Invoke-DebugPost "/clear" | ConvertTo-Json -Depth 4
   exit 0
}
if ($Logs) {
   Invoke-DebugGet "/logs"
   exit 0
}
if ($Health) {
   Invoke-DebugGet "/health" | ConvertTo-Json -Depth 6
   exit 0
}
if ($ResetOnboarding) {
   $conf = Join-Path $EmberHome "launcher.conf"
   Remove-Item $conf -ErrorAction SilentlyContinue
   Write-Host "Removed $conf"
}
if ($Sigscan) {
   $tools = Join-Path (Split-Path $TargetDir -Parent) "wintools"
   if (Test-Path $tools) { $env:PATH = "$tools;$env:PATH" }
   $env:CARGO_TARGET_DIR = $TargetDir
   & cargo +stable-x86_64-pc-windows-gnu build -q --release -p sigscan
   if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
   $sigscanArgs = @((Get-Phoenix).Exe)
   if ($Arg) { $sigscanArgs += $Arg }
   if ($Rest) { $sigscanArgs += $Rest }
   & (Join-Path $TargetDir "release\sigscan.exe") @sigscanArgs
   exit $LASTEXITCODE
}
if ($Eval) {
   Invoke-DebugPost "/eval" $Eval
   exit 0
}
if ($Events) {
   $q = if ($Arg) { "?match=$([uri]::EscapeDataString($Arg))" } else { "" }
   Invoke-DebugGet "/events$q" | ConvertTo-Json -Depth 12
   exit 0
}

# Sub-second plugin hot-reload via Remote Debug Shell
if ($HotReload) {
   $rust = Test-Path (Join-Path $RepoRoot "plugins\$HotReload\Cargo.toml")
   $entry = Join-Path $RepoRoot "plugins\$HotReload\src\index.ts"
   if (-not $rust -and -not (Test-Path $entry)) { throw "Plugin entry not found: $entry" }
   $env:ESBUILD = Find-Esbuild
   $tmpDir = Join-Path ([System.IO.Path]::GetTempPath()) "phoenix-hot"
   $tmp = Join-Path $tmpDir $(if ($rust) { "$HotReload.wasm" } else { "$HotReload.js" })
   try {
      & node (Join-Path $RepoRoot "web\tools\bundle-plugins.ts") --out $tmpDir $HotReload
      if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
      $body = [System.IO.File]::ReadAllBytes($tmp)
      $type = if ($rust) { "application/wasm" } else { "text/javascript; charset=utf-8" }
      $resp = Invoke-RestMethod -Uri "http://127.0.0.1:4242/plugins/$HotReload" -Method Put -Body $body -ContentType $type -Headers (Get-DebugHeaders)
      Write-Host "Hot-reloaded $HotReload`: $($resp | ConvertTo-Json -Compress)"
   } finally {
      Remove-Item $tmp -Force -ErrorAction SilentlyContinue
   }
   exit 0
}

# Build the loader and injector, copy plugins to Ember's home and restart
# Discord through the injector.
Push-Location $RepoRoot
try {
   $profileName = if ($Release) { "release" } else { "dev-fast" }
   if (-not $SkipBuild) {
      # Git's MinGW dlltool writes raw-dylib import libraries its ld cannot
      # link, so take dlltool from the toolchain, with the `as` it runs from
      # its own directory, and keep Git's gcc for QuickJS and SQLite.
      $tools = Join-Path (Split-Path $TargetDir -Parent) "wintools"
      if (-not (Test-Path (Join-Path $tools "as.exe"))) {
         New-Item -ItemType Directory -Force $tools | Out-Null
         $sysroot = rustup run stable-x86_64-pc-windows-gnu rustc --print sysroot
         Copy-Item (Join-Path $sysroot "lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained\dlltool.exe") $tools -Force
         Copy-Item (Get-Command as.exe).Source $tools -Force
      }
      $env:PATH = "$tools;$env:PATH"
      if (-not (Get-Command gcc.exe -ErrorAction SilentlyContinue) -and (Test-Path "C:\Program Files\Git\mingw64\bin\gcc.exe")) {
         # Newer Git for Windows keeps gcc's libiconv and libwinpthread only
         # beside cc1, so gcc.exe fails to start (0xc0000135) without it.
         $env:PATH = "$env:PATH;C:\Program Files\Git\mingw64\bin"
         Get-ChildItem "C:\Program Files\Git\mingw64\libexec\gcc\x86_64-w64-mingw32" -Directory -ErrorAction SilentlyContinue |
            ForEach-Object { $env:PATH = "$env:PATH;$($_.FullName)" }
      }
      # wasm-opt for the plugin bundler.
      $buildBin = Join-Path (Split-Path $TargetDir -Parent) "bin"
      if (Test-Path $buildBin) { $env:PATH = "$buildBin;$env:PATH" }
      $env:CARGO_TARGET_DIR = $TargetDir
      # A running Phoenix maps the DLL, so cargo can't replace it, but Windows
      # lets a mapped file be renamed.
      $dll = Join-Path $TargetDir "$profileName\phoenix.dll"
      if (Test-Path $dll) {
         Remove-Item "$dll.old" -Force -ErrorAction SilentlyContinue
         Move-Item $dll "$dll.old" -Force -ErrorAction SilentlyContinue
      }
      Write-Host "Building phoenix-loader and phoenix-inject (windows, profile=$profileName)..."
      $cargoArgs = @("+stable-x86_64-pc-windows-gnu", "build", "-p", "phoenix-loader", "-p", "phoenix-inject")
      if ($Release) { $cargoArgs += "--release" } else { $cargoArgs += @("--profile", "dev-fast") }
      & cargo @cargoArgs
      if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
   }

   $env:ESBUILD = Find-Esbuild
   node web/tools/bundle-plugins.ts
   if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
   $phoenix = Get-Phoenix
   $pluginDir = Join-Path $EmberHome "plugins"
   New-Item -ItemType Directory -Force $pluginDir | Out-Null
   (Get-Content (Join-Path $RepoRoot "web\plugins\index.json") -Raw | ConvertFrom-Json) |
      Where-Object { $_.name -ne "example" } |
      ForEach-Object { Copy-Item (Resolve-Path (Join-Path $RepoRoot "web\plugins\$($_.name).*") | Where-Object { $_.Path -match '\.(js|wasm)$' }) $pluginDir -Force }

   if (-not $NoLaunch) {
      Stop-Phoenix $phoenix
      $outDir = Join-Path $TargetDir $profileName
      $injectArgs = @()
      if ($phoenix.Discord) { $injectArgs += "--discord", $phoenix.Discord }
      # The debug shell otherwise waits for DevTools to open; -Eval and friends need it.
      $env:EMBER_DEVTOOLS = "1"
      $injectArgs += (Join-Path $outDir "phoenix.dll")
      & (Join-Path $outDir "phoenix-inject.exe") @injectArgs
      exit $LASTEXITCODE
   }
} finally {
   Pop-Location
}
