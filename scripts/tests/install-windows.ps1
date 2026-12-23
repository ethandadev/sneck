# Runs a function of the install script for Windows with the computer around it
# replaced. install-windows.test.mjs starts this file.
param([string]$Script, [string]$Body)

. $Script

$ReleaseList = "$env:SNECK_TEST_ADDRESS/releases"
$ReleaseFiles = "$env:SNECK_TEST_ADDRESS/download"
$Protocols = '=http'
$SecondsToClose = 2
$SecondsToSettle = 0.6
$realWindows = $env:OS -eq 'Windows_NT'

$folders = @{
    Programs = Join-Path $env:SNECK_TEST_FOLDER 'Programs'
    StartMenu = Join-Path $env:SNECK_TEST_FOLDER 'Start Menu'
    Curl = if ($realWindows) { (Get-Folders).Curl } else { 'curl' }
}
function Get-Folders { $folders }
function Get-Computer { @{ Build = 26100; Processor = 'AMD64'; Elevated = $false } }
function Get-SmartAppControl { 'off' }
if (-not $realWindows) {
    # Shortcuts exist only on Windows.
    function Set-Shortcut($Place) { [IO.File]::WriteAllText($Place.Shortcut, $Place.App) }
}
function Install([string]$Version = '', [switch]$Back, [switch]$SkipOriginCheck) {
    Install-Sneck $Version $Back.IsPresent $SkipOriginCheck.IsPresent
}

# Runs a step after each rename that worked, and tells it how many there were.
function After-Each-Move([scriptblock]$Step) {
    $script:real = ${function:Rename-Folder}
    $script:step = $Step
    $script:moves = 0
    function script:Rename-Folder([string]$From, [string]$To) {
        & $script:real $From $To
        $script:moves++
        & $script:step $script:moves
    }
}

try {
    . ([scriptblock]::Create($Body))
} catch {
    Write-Host $_.Exception.Message
    exit 1
}
