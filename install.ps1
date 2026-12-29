$ErrorActionPreference = 'Stop'

$script:KyckrSteps = 5
$script:KyckrStep = 0

function Write-KyckrStep {
    param([string]$Message)
    $script:KyckrStep += 1
    $percent = [Math]::Floor(($script:KyckrStep * 100) / $script:KyckrSteps)
    $filled = [Math]::Floor(($script:KyckrStep * 24) / $script:KyckrSteps)
    $empty = 24 - $filled
    $bar = ('#' * $filled) + ('-' * $empty)
    Write-Host ("Install [{0}] {1,3}%  {2}" -f $bar, $percent, $Message)
    Write-Progress -Activity 'Install' -Status $Message -PercentComplete $percent
}

function Write-KyckrBanner {
    Write-Host 'KYCKR installer'
    Write-Host 'Downloading and checking the program...'
    Write-Host ''
}

function Get-KyckrBaseUrl {
    if ($env:KYCKR_BASE_URL) {
        return $env:KYCKR_BASE_URL
    }
    $repo = 'd31ma/KYCKR'
    return "https://github.com/$repo/releases/download/v26.46.02"
}

function Get-KyckrInstallDirectory {
    if ($env:KYCKR_INSTALL_DIR) {
        return $env:KYCKR_INSTALL_DIR
    }
    $directory = Join-Path $env:LOCALAPPDATA 'Kyckr'
    return $directory
}

function Get-KyckrArchitecture {
    $architecture = ''
    try {
        $architecture = [string][System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture
    } catch {
        $architecture = ''
    }
    if (-not $architecture) {
        $architecture = $env:PROCESSOR_ARCHITECTURE
        if ($env:PROCESSOR_ARCHITEW6432) {
            $architecture = $env:PROCESSOR_ARCHITEW6432
        }
    }
    if ($architecture -eq 'Arm64') {
        return 'arm64'
    }
    return 'x64'
}

function Get-KyckrAsset {
    param([string]$Architecture)
    return "kyckr-windows-$Architecture.exe"
}

function Get-KyckrChecksums {
    param([string]$BaseUrl)
    $sumsContent = (Invoke-WebRequest -Uri "$BaseUrl/SHA256SUMS" -UseBasicParsing).Content
    if ($sumsContent -is [byte[]]) {
        return [Text.Encoding]::UTF8.GetString($sumsContent)
    }
    return [string]$sumsContent
}

function Assert-KyckrChecksum {
    param([string]$BaseUrl, [string]$asset, [string]$download)
    $sums = Get-KyckrChecksums $BaseUrl
    $pattern = "^[0-9a-fA-F]{64}\s+$([regex]::Escape($asset))$"
    $line = $sums -split "`n" | Where-Object { $_.Trim() -match $pattern } | Select-Object -First 1
    if (-not $line) {
        throw "No checksum published for $asset. Aborting."
    }
    $expected = ($line.Trim() -split '\s+')[0].ToLower()
    $actual = (Get-FileHash -Algorithm SHA256 $download).Hash.ToLower()
    if ($expected -ne $actual) {
        throw "Checksum mismatch for $asset. Aborting."
    }
}

function Install-KyckrBinary {
    param([string]$download, [string]$exe, [string]$backup)
    if (Test-Path $exe) {
        [IO.File]::Replace($download, $exe, $backup)
        Remove-Item $backup -Force
        return
    }
    Move-Item -Path $download -Destination $exe
}

function Add-KyckrToUserPath {
    param([string]$dest)
    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    if ($userPath -like "*$dest*") {
        return
    }
    [Environment]::SetEnvironmentVariable('Path', "$userPath;$dest", 'User')
    Write-Host "Added $dest to your user PATH (restart your terminal to pick it up)."
}

function Invoke-KyckrInstall {
    $base = Get-KyckrBaseUrl
    $architecture = Get-KyckrArchitecture
    $asset = Get-KyckrAsset $architecture

    Write-KyckrBanner
    Write-KyckrStep "Detected windows/$architecture"

    $dest = Get-KyckrInstallDirectory
    New-Item -ItemType Directory -Force -Path $dest | Out-Null
    $exe = Join-Path $dest 'kyckr.exe'
    $download = Join-Path $dest ("kyckr-{0}.download" -f [Guid]::NewGuid().ToString('N'))
    $backup = Join-Path $dest ("kyckr-{0}.backup" -f [Guid]::NewGuid().ToString('N'))
    Write-KyckrStep "Selected install directory: $dest"

    try {
        Write-KyckrStep "Downloading $asset"
        Invoke-WebRequest -Uri "$base/$asset" -OutFile $download

        Write-KyckrStep 'Verifying release checksum'
        Assert-KyckrChecksum $base $asset $download

        Write-KyckrStep 'Installing kyckr'
        Install-KyckrBinary $download $exe $backup
    } finally {
        Remove-Item $download -Force -ErrorAction SilentlyContinue
        Remove-Item $backup -Force -ErrorAction SilentlyContinue
    }

    Add-KyckrToUserPath $dest
    Write-Host "Installed kyckr to $exe"

    Write-Progress -Activity 'Install' -Completed
    Write-Host "Run 'kyckr --help' to get started."
}

Invoke-KyckrInstall
