# Installs the latest WheelAI release on Windows 11:
#
#   irm https://raw.githubusercontent.com/YogeshSathasivam/wheelai/main/scripts/install.ps1 | iex
#
# It downloads the release zip from GitHub, checks its SHA-256, version and signature, and hands
# it to WheelAI's own installer. That closes a running copy, installs WheelAI into
# %LOCALAPPDATA%\Programs\WheelAI, adds it to the Start menu and Settings > Apps, and opens it.
# Files that curl downloads carry no mark of the web, so SmartScreen doesn't stop the first launch.
# Run it again at any time to reinstall the latest version.
#
# WHEELAI_VERSION  install this version instead of the latest, e.g. 0.2.0
# WHEELAI_NO_OPEN  set to 1 to install without opening WheelAI

function Install-WheelAI {
  $ErrorActionPreference = 'Stop'
  $repo = if ($env:WHEELAI_REPO) { $env:WHEELAI_REPO } else { 'YogeshSathasivam/wheelai' }
  $base = if ($env:WHEELAI_DOWNLOAD_BASE) { $env:WHEELAI_DOWNLOAD_BASE.TrimEnd('/') } else { "https://github.com/$repo/releases" }
  # HTTPS only, except for a local test server named in WHEELAI_DOWNLOAD_BASE.
  $proto = if ($env:WHEELAI_DOWNLOAD_BASE) { '=https,http' } else { '=https' }

  if ($env:OS -ne 'Windows_NT') { Fail 'This installer is for Windows. On a Mac, use install.sh.' }
  $nt = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
  if ([int]$nt.CurrentBuildNumber -lt 22000) { Fail 'WheelAI needs Windows 11.' }
  # The machine's own architecture, even from an emulated x64 PowerShell on Arm.
  $native = (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Environment').PROCESSOR_ARCHITECTURE
  $arch = switch ($native) { 'AMD64' { 'x64' } 'ARM64' { 'arm64' } default { $null } }
  if (-not $arch) { Fail 'WheelAI runs on 64-bit Windows 11, x64 or Arm.' }
  if ($env:WHEELAI_DIR) {
    Fail 'WHEELAI_DIR is for macOS. On Windows, WheelAI installs in %LOCALAPPDATA%\Programs\WheelAI so it can update itself.'
  }
  $curl = Join-Path $env:SystemRoot 'System32\curl.exe'

  $version = $env:WHEELAI_VERSION
  if (-not $version) {
    Say 'Finding the latest release'
    $latest = & $curl -fsSLI --proto $proto -o NUL -w '%{url_effective}' "$base/latest"
    if ($LASTEXITCODE -ne 0) { Fail "Couldn't reach GitHub. Check your connection and try again." }
    $version = ($latest -split '/v')[-1]
  }
  $version = "$version".TrimStart('v')
  if ($version -notmatch '^\d+\.\d+\.\d+$') { Fail 'No WheelAI release is published yet.' }

  $work = Join-Path ([IO.Path]::GetTempPath()) ('wheelai-' + [guid]::NewGuid().ToString('N'))
  New-Item -ItemType Directory -Path $work | Out-Null
  try {
    $zip = "WheelAI-$version-windows-$arch.zip"
    $zipPath = Join-Path $work $zip
    Say "Downloading WheelAI $version"
    & $curl -fL --progress-bar --proto $proto -o $zipPath "$base/download/v$version/$zip"
    if ($LASTEXITCODE -ne 0) { Fail "Couldn't download $zip." }
    & $curl -fsSL --proto $proto -o "$zipPath.sha256" "$base/download/v$version/$zip.sha256"
    if ($LASTEXITCODE -ne 0) { Fail "Couldn't download the checksum for $zip." }

    Say 'Checking the download'
    $want = ("$(Get-Content -Raw -LiteralPath "$zipPath.sha256")".Trim() -split '\s+')[0].ToLowerInvariant()
    $got = (Get-FileHash -Algorithm SHA256 -LiteralPath $zipPath).Hash.ToLowerInvariant()
    if ($want.Length -ne 64 -or $want -ne $got) {
      Fail "The download doesn't match its checksum, so nothing was installed. Try again."
    }
    $unpacked = Join-Path $work 'unpacked'
    Expand-Archive -LiteralPath $zipPath -DestinationPath $unpacked
    # One folder holding the exe, as the release packs it.
    $items = @(Get-ChildItem -LiteralPath $unpacked -Force)
    $exe = if ($items.Count -eq 1 -and $items[0].PSIsContainer) { Join-Path $items[0].FullName 'wheelai.exe' }
    if (-not $exe -or -not (Test-Path -LiteralPath $exe -PathType Leaf)) { Fail "The download isn't WheelAI." }
    $info = (Get-Item -LiteralPath $exe).VersionInfo
    if ($info.ProductName -ne 'WheelAI' -or $info.ProductVersion -ne $version) { Fail "The download isn't WheelAI $version." }
    $signature = Get-AuthenticodeSignature -LiteralPath $exe
    switch ($signature.Status) {
      'Valid' {}
      'NotSigned' { Write-Warning "This WheelAI build isn't signed yet." }
      default { Fail "The download's signature is broken, so nothing was installed." }
    }

    # WheelAI's installer closes a running copy, swaps the folder in one move and opens it.
    Say 'Installing WheelAI'
    $setup = @('--install-windows', '--quiet', '--payload', "`"$zipPath`"")
    if ($env:WHEELAI_NO_OPEN -eq '1') { $setup += '--no-launch' }
    $log = Join-Path $work 'install.log'
    $p = Start-Process -FilePath $exe -ArgumentList $setup -PassThru -WindowStyle Hidden -RedirectStandardError $log
    $null = $p.Handle
    $p.WaitForExit()
    if ($p.ExitCode -ne 0) {
      $why = if (Test-Path -LiteralPath $log) { "$(Get-Content -Raw -LiteralPath $log)".Trim() }
      Fail "WheelAI's installer stopped. $why"
    }

    Write-Host ''
    Write-Host "WheelAI $version is installed in $env:LOCALAPPDATA\Programs\WheelAI."
    Write-Host 'It updates itself from now on. Find it in the Start menu or the system tray.'
  } finally {
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
  }
}

function Say([string]$message) {
  Write-Host '==> ' -NoNewline -ForegroundColor Cyan
  Write-Host $message
}
function Fail([string]$message) { throw $message }

# Everything runs from Install-WheelAI, so a partly downloaded script does nothing. Errors don't
# `exit`, which would close the window `irm | iex` runs in.
try {
  Install-WheelAI
} catch {
  Write-Host "Error: $($_.Exception.Message)" -ForegroundColor Red
  $global:LASTEXITCODE = 1
}
