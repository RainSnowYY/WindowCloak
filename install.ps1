#Requires -Version 5.1
<#
.SYNOPSIS
    Install, update, or uninstall WindowCloak for the current user.

.DESCRIPTION
    Downloads WindowCloak.exe from the latest GitHub release into
    %LOCALAPPDATA%\Programs\WindowCloak\, verifies SHA256SUMS when that
    file is published, creates a Start Menu shortcut, and launches the app.

    Settings live next to the exe as cloak.cfg. Updates never delete an
    existing cloak.cfg. Uninstall keeps cloak.cfg unless -Purge is set.

.PARAMETER Startup
    Register WindowCloak to start when you sign in (HKCU Run).

.PARAMETER Uninstall
    Stop WindowCloak, remove the Start Menu shortcut, startup entry, and exe.

.PARAMETER Purge
    With -Uninstall, also delete cloak.cfg and the install folder.

.EXAMPLE
    irm https://raw.githubusercontent.com/RainSnowYY/WindowCloak/main/install.ps1 | iex

.EXAMPLE
    .\install.ps1 -Startup

.EXAMPLE
    .\install.ps1 -Uninstall

.EXAMPLE
    .\install.ps1 -Uninstall -Purge
#>
[CmdletBinding()]
param(
    [switch]$Startup,
    [switch]$Uninstall,
    [switch]$Purge
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$script:Repo = 'RainSnowYY/WindowCloak'
$script:AssetName = 'WindowCloak.exe'
$script:SumsName = 'SHA256SUMS'
$script:ProcessName = 'WindowCloak'
$script:RunKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$script:RunValue = 'WindowCloak'
$script:UserAgent = 'WindowCloak-Installer'

function Write-InstallInfo {
    param([Parameter(Mandatory = $true)][string]$Message)
    Write-Host $Message
}

function Write-InstallError {
    param([Parameter(Mandatory = $true)][string]$Message)
    Write-Host "ERROR: $Message" -ForegroundColor Red
}

function Get-InstallDir {
    if ([string]::IsNullOrWhiteSpace($env:LOCALAPPDATA)) {
        throw 'LOCALAPPDATA is not set. This installer must run in a normal Windows user session.'
    }
    return (Join-Path $env:LOCALAPPDATA 'Programs\WindowCloak')
}

function Get-ExePath {
    return (Join-Path (Get-InstallDir) $script:AssetName)
}

function Get-ConfigPath {
    return (Join-Path (Get-InstallDir) 'cloak.cfg')
}

function Get-ShortcutPath {
    if ([string]::IsNullOrWhiteSpace($env:APPDATA)) {
        throw 'APPDATA is not set. This installer must run in a normal Windows user session.'
    }
    $programs = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
    return (Join-Path $programs 'WindowCloak.lnk')
}

function Assert-Windows {
    $isWindowsOs = $true
    if (Get-Variable -Name IsWindows -ErrorAction SilentlyContinue) {
        $isWindowsOs = [bool]$IsWindows
    }
    elseif ($env:OS -ne 'Windows_NT') {
        $isWindowsOs = $false
    }
    if (-not $isWindowsOs) {
        throw 'WindowCloak is a Windows app. Run this installer in Windows PowerShell or PowerShell on Windows 10 or 11.'
    }
}

function Enable-Tls12 {
    try {
        [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    }
    catch {
        Write-Verbose 'TLS 1.2 could not be enabled; continuing with the default protocol.'
    }
}

function Get-HttpStatusCode {
    param($ErrorRecord)
    $response = $ErrorRecord.Exception.Response
    if ($null -eq $response) {
        return $null
    }
    try {
        return [int]$response.StatusCode
    }
    catch {
        return $null
    }
}

function Save-RemoteFile {
    param(
        [Parameter(Mandatory = $true)][string]$Uri,
        [Parameter(Mandatory = $true)][string]$OutFile,
        [switch]$AllowNotFound
    )

    try {
        Invoke-WebRequest -Uri $Uri -OutFile $OutFile -UseBasicParsing -Headers @{ 'User-Agent' = $script:UserAgent }
        return $true
    }
    catch {
        $status = Get-HttpStatusCode -ErrorRecord $_
        if ($AllowNotFound -and $status -eq 404) {
            if (Test-Path -LiteralPath $OutFile) {
                Remove-Item -LiteralPath $OutFile -Force
            }
            return $false
        }
        $detail = $_.Exception.Message
        if ($status) {
            throw "Download failed ($status) for $Uri. $detail"
        }
        throw "Download failed for $Uri. $detail"
    }
}

function Get-Sha256Hex {
    param([Parameter(Mandatory = $true)][string]$Path)
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-ExpectedChecksum {
    param(
        [Parameter(Mandatory = $true)][string]$SumsPath,
        [Parameter(Mandatory = $true)][string]$FileName
    )

    $lines = Get-Content -LiteralPath $SumsPath -ErrorAction Stop
    foreach ($raw in $lines) {
        $line = $raw.Trim()
        if ([string]::IsNullOrWhiteSpace($line) -or $line.StartsWith('#')) {
            continue
        }
        if ($line -match '^(?<hash>[A-Fa-f0-9]{64})\s+\*?(?<name>.+)$') {
            $name = [System.IO.Path]::GetFileName($Matches['name'].Trim())
            if ($name -eq $FileName) {
                return $Matches['hash'].ToLowerInvariant()
            }
        }
    }
    throw "SHA256SUMS is present but does not list $FileName."
}

function Stop-WindowCloak {
    $procs = @(Get-Process -Name $script:ProcessName -ErrorAction SilentlyContinue)
    if ($procs.Count -eq 0) {
        return
    }

    Write-InstallInfo 'Stopping the running WindowCloak instance...'
    foreach ($proc in $procs) {
        try {
            Stop-Process -Id $proc.Id -Force -ErrorAction Stop
        }
        catch {
            throw "Could not stop WindowCloak (PID $($proc.Id)). Close it from the tray icon and retry. $($_.Exception.Message)"
        }
    }

    $deadline = (Get-Date).AddSeconds(15)
    while ((Get-Date) -lt $deadline) {
        $left = @(Get-Process -Name $script:ProcessName -ErrorAction SilentlyContinue)
        if ($left.Count -eq 0) {
            return
        }
        Start-Sleep -Milliseconds 200
    }

    throw 'WindowCloak is still running. Close it from the tray icon and retry.'
}

function New-StartMenuShortcut {
    param(
        [Parameter(Mandatory = $true)][string]$ExePath,
        [Parameter(Mandatory = $true)][string]$InstallDir
    )

    $shortcutPath = Get-ShortcutPath
    $shortcutDir = Split-Path -Parent $shortcutPath
    if (-not (Test-Path -LiteralPath $shortcutDir)) {
        New-Item -ItemType Directory -Path $shortcutDir -Force | Out-Null
    }

    $shell = New-Object -ComObject WScript.Shell
    try {
        $shortcut = $shell.CreateShortcut($shortcutPath)
        $shortcut.TargetPath = $ExePath
        $shortcut.WorkingDirectory = $InstallDir
        $shortcut.WindowStyle = 1
        $shortcut.Description = 'WindowCloak'
        $shortcut.IconLocation = "$ExePath,0"
        $shortcut.Save()
    }
    finally {
        [void][System.Runtime.InteropServices.Marshal]::ReleaseComObject($shell)
    }
}

function Remove-StartMenuShortcut {
    $shortcutPath = Get-ShortcutPath
    if (Test-Path -LiteralPath $shortcutPath) {
        Remove-Item -LiteralPath $shortcutPath -Force
    }
}

function Get-AutostartCommand {
    param([Parameter(Mandatory = $true)][string]$ExePath)
    return ('"{0}"' -f $ExePath)
}

function Test-AutostartEnabled {
    if (-not (Test-Path -LiteralPath $script:RunKey)) {
        return $false
    }
    $item = Get-ItemProperty -LiteralPath $script:RunKey -ErrorAction SilentlyContinue
    if ($null -eq $item) {
        return $false
    }
    $prop = $item.PSObject.Properties[$script:RunValue]
    return ($null -ne $prop -and -not [string]::IsNullOrWhiteSpace([string]$prop.Value))
}

function Set-Autostart {
    param(
        [Parameter(Mandatory = $true)][bool]$Enable,
        [string]$ExePath
    )

    if (-not (Test-Path -LiteralPath $script:RunKey)) {
        New-Item -Path $script:RunKey -Force | Out-Null
    }

    if ($Enable) {
        if ([string]::IsNullOrWhiteSpace($ExePath)) {
            throw 'Cannot enable startup without the installed exe path.'
        }
        New-ItemProperty -LiteralPath $script:RunKey -Name $script:RunValue -Value (Get-AutostartCommand -ExePath $ExePath) -PropertyType String -Force | Out-Null
    }
    elseif (Test-AutostartEnabled) {
        Remove-ItemProperty -LiteralPath $script:RunKey -Name $script:RunValue -ErrorAction SilentlyContinue
    }
}

function Install-WindowCloak {
    Enable-Tls12

    $installDir = Get-InstallDir
    $exePath = Get-ExePath
    $configPath = Get-ConfigPath
    $downloadRoot = "https://github.com/$($script:Repo)/releases/latest/download"
    $exeUrl = "$downloadRoot/$($script:AssetName)"
    $sumsUrl = "$downloadRoot/$($script:SumsName)"

    $tempDir = Join-Path $env:TEMP ("WindowCloak-install-" + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $tempDir -Force | Out-Null
    $tempExe = Join-Path $tempDir $script:AssetName
    $tempSums = Join-Path $tempDir $script:SumsName

    try {
        Write-InstallInfo "Downloading $($script:AssetName) from the latest GitHub release..."
        [void](Save-RemoteFile -Uri $exeUrl -OutFile $tempExe)
        if (-not (Test-Path -LiteralPath $tempExe)) {
            throw "The download finished but $($script:AssetName) is missing."
        }
        $size = (Get-Item -LiteralPath $tempExe).Length
        if ($size -lt 1024) {
            throw "Downloaded $($script:AssetName) is too small ($size bytes). The latest release asset may be missing."
        }

        $haveSums = Save-RemoteFile -Uri $sumsUrl -OutFile $tempSums -AllowNotFound
        if ($haveSums) {
            $expected = Get-ExpectedChecksum -SumsPath $tempSums -FileName $script:AssetName
            $actual = Get-Sha256Hex -Path $tempExe
            if ($actual -ne $expected) {
                throw "Checksum mismatch for $($script:AssetName). Expected $expected, got $actual. The file was not installed."
            }
            Write-InstallInfo "SHA256 checksum verified."
        }
        else {
            Write-InstallInfo 'SHA256SUMS is not published for this release; skipping checksum verification.'
        }

        Stop-WindowCloak

        if (-not (Test-Path -LiteralPath $installDir)) {
            New-Item -ItemType Directory -Path $installDir -Force | Out-Null
        }

        $configExisted = Test-Path -LiteralPath $configPath
        Copy-Item -LiteralPath $tempExe -Destination $exePath -Force
        if ($configExisted -and -not (Test-Path -LiteralPath $configPath)) {
            throw "cloak.cfg disappeared during update. Restore it from backup if you have one, then retry."
        }

        New-StartMenuShortcut -ExePath $exePath -InstallDir $installDir

        if ($Startup) {
            Set-Autostart -Enable $true -ExePath $exePath
            Write-InstallInfo 'Startup is enabled. WindowCloak will run when you sign in.'
        }
        elseif (Test-AutostartEnabled) {
            Set-Autostart -Enable $true -ExePath $exePath
            Write-InstallInfo 'Updated the existing startup entry to the installed exe.'
        }

        Write-InstallInfo "Installed to $exePath"
        if (Test-Path -LiteralPath $configPath) {
            Write-InstallInfo "Kept existing settings at $configPath"
        }

        Write-InstallInfo 'Launching WindowCloak...'
        Start-Process -FilePath $exePath -WorkingDirectory $installDir | Out-Null
        Write-InstallInfo 'WindowCloak is running in the tray. Focus a window and press the back side button.'
    }
    finally {
        if (Test-Path -LiteralPath $tempDir) {
            Remove-Item -LiteralPath $tempDir -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}

function Uninstall-WindowCloak {
    $installDir = Get-InstallDir
    $exePath = Get-ExePath
    $configPath = Get-ConfigPath

    Stop-WindowCloak
    Remove-StartMenuShortcut
    Set-Autostart -Enable $false

    if (Test-Path -LiteralPath $exePath) {
        Remove-Item -LiteralPath $exePath -Force
        Write-InstallInfo "Removed $exePath"
    }
    else {
        Write-InstallInfo 'WindowCloak.exe was not found in the install folder.'
    }

    if ($Purge) {
        if (Test-Path -LiteralPath $configPath) {
            Remove-Item -LiteralPath $configPath -Force
            Write-InstallInfo "Removed $configPath"
        }
        if (Test-Path -LiteralPath $installDir) {
            $leftover = @(Get-ChildItem -LiteralPath $installDir -Force -ErrorAction SilentlyContinue)
            if ($leftover.Count -eq 0) {
                Remove-Item -LiteralPath $installDir -Force
                Write-InstallInfo "Removed $installDir"
            }
        }
        Write-InstallInfo 'WindowCloak has been uninstalled and settings were deleted.'
    }
    else {
        if (Test-Path -LiteralPath $configPath) {
            Write-InstallInfo "Kept settings at $configPath. Re-run with -Uninstall -Purge to delete them."
        }
        elseif ((Test-Path -LiteralPath $installDir) -and (@(Get-ChildItem -LiteralPath $installDir -Force -ErrorAction SilentlyContinue).Count -eq 0)) {
            Remove-Item -LiteralPath $installDir -Force
        }
        Write-InstallInfo 'WindowCloak has been uninstalled.'
    }
}

try {
    Assert-Windows

    if ($Purge -and -not $Uninstall) {
        throw '-Purge can only be used together with -Uninstall.'
    }
    if ($Startup -and $Uninstall) {
        throw '-Startup cannot be combined with -Uninstall.'
    }

    if ($Uninstall) {
        Uninstall-WindowCloak
    }
    else {
        Install-WindowCloak
    }
}
catch {
    Write-InstallError -Message $_.Exception.Message
    throw
}
