# Installs or updates Sneck on Windows 11 (x64) for you alone, or goes back to
# the version before. In a normal PowerShell or Terminal window, not as
# administrator:
#
#   powershell -ExecutionPolicy Bypass -File install-windows.ps1
#   powershell -ExecutionPolicy Bypass -File install-windows.ps1 -Version 0.2.0
#   powershell -ExecutionPolicy Bypass -File install-windows.ps1 -Back
#
# It downloads and checks a release and proves that it starts. Only then does it
# close Sneck and put the new copy in place. It never touches your data, never
# changes a security setting and installs no certificate.
#
# It can be stopped at any point. The next run finishes or undoes what is left.
#
# This works with the Windows PowerShell 5.1 that is part of Windows. Only plain
# ASCII is used here, because 5.1 reads other characters wrongly. Everything is
# a function that the last lines start, so a script that arrived only in part
# does nothing.
param(
    [string]$Version = '',
    [switch]$Back
)

Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'

$Repository = 'ethandadev/sneck'
$ReleaseList = "https://api.github.com/repos/$Repository/releases?per_page=100"
$ReleaseFiles = "https://github.com/$Repository/releases/download"
$BuildRecords = "https://api.github.com/repos/$Repository/attestations"
$ReleaseWorkflow = "https://github.com/$Repository/.github/workflows/release.yml"
$Protocols = '=https'
$SecondsToClose = 20
$SecondsToSettle = 4

# Windows ties notifications to these two values. They must never change.
$AppId = 'sneck.launcher'
$ToastActivator = '7edcf83a-caa6-4e5b-9c36-ed31d9be9f2a'

# --- What differs between computers. The tests replace these functions. ---

function Get-Folders {
    @{
        Programs = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Programs'
        StartMenu = [Environment]::GetFolderPath('Programs')
        Curl = Join-Path ([Environment]::SystemDirectory) 'curl.exe'
    }
}

function Get-Computer {
    $windows = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
    $machine = Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Environment'
    $user = New-Object Security.Principal.WindowsPrincipal ([Security.Principal.WindowsIdentity]::GetCurrent())
    @{
        Build = [int]$windows.CurrentBuildNumber
        Processor = $machine.PROCESSOR_ARCHITECTURE
        Elevated = $user.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
    }
}

# Reads whether Smart App Control is on. This script never changes it.
function Get-SmartAppControl {
    $policy = Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\CI\Policy' -ErrorAction SilentlyContinue
    if ($null -eq $policy -or -not $policy.PSObject.Properties['VerifiedAndReputablePolicyState']) { return 'unknown' }
    switch ($policy.VerifiedAndReputablePolicyState) {
        0 { 'off' }
        1 { 'on' }
        2 { 'evaluation' }
        default { 'unknown' }
    }
}

function Get-HomeFolder {
    [Environment]::GetFolderPath('UserProfile')
}

# Windows PowerShell keeps the policy it was started with in a variable that every
# program inherits. Sneck must not pass it on to each PowerShell it opens later.
function Start-App([string]$Program) {
    $policy = $env:PSExecutionPolicyPreference
    $env:PSExecutionPolicyPreference = $null
    try {
        Start-Process -FilePath $Program -WorkingDirectory (Get-HomeFolder)
    } finally {
        $env:PSExecutionPolicyPreference = $policy
    }
}

# --- Small helpers ---

function Write-Line([string]$Text) {
    Write-Host $Text
}

function Stop-Here([string[]]$Lines) {
    throw ($Lines -join [Environment]::NewLine)
}

function Test-Version([string]$Text) {
    $Text -cmatch '\A(0|[1-9][0-9]{0,5})\.(0|[1-9][0-9]{0,5})\.(0|[1-9][0-9]{0,5})\z'
}

function Test-Newer([string]$First, [string]$Second) {
    [version]$First -gt [version]$Second
}

# Runs a program without a window and returns its exit code and output. Windows
# PowerShell turns error output of a redirected program into errors of the
# script, which is why this does not use the call operator. No argument here
# contains a quote or ends with a backslash, so quoting them is simple.
function Invoke-Program([string]$Program, [string[]]$Arguments, [int]$Seconds) {
    $start = New-Object Diagnostics.ProcessStartInfo
    $start.FileName = $Program
    $start.Arguments = ($Arguments | ForEach-Object { '"' + $_ + '"' }) -join ' '
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    try {
        $process = [Diagnostics.Process]::Start($start)
    } catch {
        return @{ Code = -1; Output = ''; Errors = $_.Exception.GetBaseException().Message }
    }
    try {
        $output = $process.StandardOutput.ReadToEndAsync()
        $errors = $process.StandardError.ReadToEndAsync()
        if (-not $process.WaitForExit($Seconds * 1000)) {
            $process.Kill()
            return @{ Code = -1; Output = ''; Errors = "It did not finish within $Seconds seconds." }
        }
        $process.WaitForExit()
        return @{ Code = $process.ExitCode; Output = $output.Result.Trim(); Errors = $errors.Result.Trim() }
    } finally {
        $process.Dispose()
    }
}

# Reads the version that the installer wrote next to a copy, or nothing if there
# is none.
function Get-CopyVersion([string]$Folder) {
    $file = Join-Path $Folder 'version.txt'
    if (-not (Test-Path -LiteralPath $file)) { return '' }
    $text = [IO.File]::ReadAllText($file).Trim()
    if (Test-Version $text) { $text } else { '' }
}

# A virus scanner can hold a new file for a moment, so a step that Windows
# refuses is tried again for a few seconds.
function Invoke-Patiently([scriptblock]$Step) {
    for ($try = 1; ; $try++) {
        try {
            & $Step
            return
        } catch {
            if ($try -ge 20) { throw }
            Start-Sleep -Milliseconds 250
        }
    }
}

# Move fails if the target exists, and never merges.
function Rename-Folder([string]$From, [string]$To) {
    Invoke-Patiently { [IO.Directory]::Move($From, $To) }
}

# Only for what nothing needs anymore, so failing to delete it does no harm.
function Remove-Folder([string]$Folder) {
    if (-not (Test-Path -LiteralPath $Folder)) { return }
    try {
        Invoke-Patiently { Remove-Item -LiteralPath $Folder -Recurse -Force }
    } catch {
        Write-Line "This could not be deleted yet, so the next run tries again: $Folder"
    }
}

# --- Replacing ---

# Undoes the renames of a replacement that did not reach the last one, and those
# of one that did after its app was taken away.
function Repair-Folders($Place) {
    if (-not (Test-Path -LiteralPath $Place.App)) {
        [IO.File]::Delete($Place.Unconfirmed)
        if (Test-Path -LiteralPath $Place.Previous) { Rename-Folder $Place.Previous $Place.App }
    }
    if ((Test-Path -LiteralPath $Place.Aside) -and -not (Test-Path -LiteralPath $Place.Previous)) {
        Rename-Folder $Place.Aside $Place.Previous
    }
    # Only a copy that was replaced for good is left, or one that is still needed
    # in case the new copy does not stay open.
    if (-not (Test-Path -LiteralPath $Place.Unconfirmed)) { Remove-Folder $Place.Aside }
}

# Ends the script after Windows refused to move a folder. The next run goes on from
# where this one stopped. Until then, an installed copy that was closed for this is
# opened again, if it is still there.
function Stop-Refused($Place, [string]$Problem, [string]$Reason, [bool]$WasRunning = $false) {
    $lines = @($Problem, 'Close programs that may use its folder, then run this again.')
    if (-not (Test-Path -LiteralPath $Place.App)) {
        $lines += 'Sneck cannot be opened until then.'
    } elseif ($WasRunning) {
        $null = Start-Sneck $Place
    }
    Stop-Here ($lines + $Reason)
}

# Takes the installed copy away and puts the one before it in its place. After
# going back, the two copies change places instead, so that none is lost.
function Undo-Replacement($Place) {
    $target = Join-Path $Place.Work ('discarded-' + [IO.Path]::GetRandomFileName())
    if ((Test-Path -LiteralPath $Place.Unconfirmed) -and
        [IO.File]::ReadAllText($Place.Unconfirmed).Trim() -eq 'back') { $target = $Place.Aside }
    Rename-Folder $Place.App $target
    Repair-Folders $Place
}

# Closes Sneck and puts a copy in place with three renames: previous to aside, app
# to previous, the new copy to app. Going back is the same, with aside as the new
# copy.
#
# The mark is written while there is no app, and removed when the new copy was
# seen to stay open. So a mark next to an app always means that nobody has seen
# this app stay open yet.
#
# If a rename fails, or Ctrl+C arrives, everything is put back. If Windows refuses
# that too, the next run does it.
function Switch-Folders($Place, [string]$Kind, [string]$New) {
    $wasRunning = Close-Sneck $Place
    $before = if (Test-Path -LiteralPath $Place.App) { ' The one from before is still there.' } else { '' }
    $finished = $false
    try {
        if (Test-Path -LiteralPath $Place.Previous) { Rename-Folder $Place.Previous $Place.Aside }
        if (Test-Path -LiteralPath $Place.App) { Rename-Folder $Place.App $Place.Previous }
        [IO.File]::WriteAllText($Place.Unconfirmed, $Kind)
        Rename-Folder $New $Place.App
        $finished = $true
    } catch {
        Stop-Here "Windows did not let this script put the new copy in place.$before",
            'Close programs that may use its folder, then run this again.',
            $_.Exception.GetBaseException().Message
    } finally {
        if (-not $finished) {
            try {
                if ((Test-Path -LiteralPath $Place.Unconfirmed) -and (Test-Path -LiteralPath $Place.App)) {
                    Undo-Replacement $Place
                } else {
                    Repair-Folders $Place
                }
            } catch {
                Stop-Refused $Place 'The replacement was not finished, and Windows did not let this script undo it.' `
                    $_.Exception.GetBaseException().Message $wasRunning
            }
            if ($wasRunning) { $null = Start-Sneck $Place }
        }
    }
}

function Confirm-Replacement($Place) {
    [IO.File]::Delete($Place.Unconfirmed)
    Remove-Folder $Place.Aside
}

# True if anything runs from the installed copy.
function Test-Running($Place) {
    $folder = $Place.App + [IO.Path]::DirectorySeparatorChar
    foreach ($process in Get-Process) {
        # Windows does not show the path of processes that belong to others.
        $path = try { $process.Path } catch { $null }
        if ($path -and $path.StartsWith($folder, [StringComparison]::OrdinalIgnoreCase)) { return $true }
    }
    $false
}

# Returns whether it was running. The copy in $Copy passes the request on, by
# default the installed one. Any copy can.
function Close-Sneck($Place, [string]$Copy = $Place.App) {
    if (-not (Test-Running $Place)) { return $false }
    Write-Line 'Closing Sneck.'
    $null = Invoke-Program (Join-Path $Copy 'sneck.exe') @('--quit') 30
    $limit = (Get-Date).AddSeconds($SecondsToClose)
    while (Test-Running $Place) {
        if ((Get-Date) -gt $limit) {
            Stop-Here 'Sneck, or something it started, is still running, so it was not replaced.',
                'Choose Quit from its icon in the notification area, then run this again.'
        }
        Start-Sleep -Milliseconds 200
    }
    $true
}

# Starts the installed copy. True if it is still running after a few seconds.
function Start-Sneck($Place) {
    Write-Line "Starting Sneck $(Get-CopyVersion $Place.App). This takes a few seconds."
    try {
        Start-App (Join-Path $Place.App 'sneck.exe')
    } catch {
        return $false
    }
    Start-Sleep -Milliseconds ([int]($SecondsToSettle * 1000))
    Test-Running $Place
}

# --- Checking ---

function Assert-Computer {
    if ("$($ExecutionContext.SessionState.LanguageMode)" -ne 'FullLanguage') {
        Stop-Here 'Windows allows only limited scripts here, which is what Smart App Control or a work',
            'policy does to a script it does not know. Nothing was changed.'
    }
    $computer = Get-Computer
    if ($computer.Elevated) {
        Stop-Here 'Run this in a normal window, not as administrator. Sneck is installed for you alone.'
    }
    if ($computer.Build -lt 26100) {
        Stop-Here "Sneck needs Windows 11 24H2 or later (build 26100). This PC has build $($computer.Build)."
    }
    if ($computer.Processor -ne 'AMD64') {
        Stop-Here 'Sneck needs a PC with an x64 processor.'
    }
}

# Returns why a copy does not run here, or nothing if it does.
function Get-StartProblem([string]$Folder, [string]$Expected, [string]$Work) {
    $sneck = Invoke-Program (Join-Path $Folder 'sneck.exe') @('--version') 60
    $check = Join-Path $Work 'check.cjs'
    [IO.File]::WriteAllText($check, 'console.log(process.versions.node.length > 0 && 6 * 7);')
    $node = Invoke-Program (Join-Path $Folder 'node.exe') @($check) 60
    if ($Expected -and $sneck.Output -eq $Expected -and $node.Output -eq '42') { return }

    "Sneck $Expected does not start on this PC."
    foreach ($result in $sneck, $node) { if ($result.Errors) { $result.Errors } }
    if ((Get-SmartAppControl) -eq 'on') {
        'Smart App Control is on, and it blocks programs that are not signed, such as Sneck.'
        'It has no exception for a single program. docs/install.md lists what you can choose.'
    }
}

# Proves that a copy can run here, before it replaces anything.
function Assert-Starts([string]$Folder, [string]$Expected, [string]$Work) {
    $problem = @(Get-StartProblem $Folder $Expected $Work)
    if ($problem) { Stop-Here ($problem + 'Nothing was changed.') }
}

# Downloads a file. Returns the status of the answer, 000 if there was none, and
# whether the file is complete.
#
# --disable must come first. It ignores a .curlrc, which may turn off the check of
# the certificate. A server may ask for a pause before a retry, and an hour of
# silence is too long. When curl gives up for that reason, some versions (8.14 to
# 8.18 at least) say that all went well, so only the answer 200 counts.
function Receive-File($Place, [string]$Address, [string]$File) {
    $result = Invoke-Program $Place.Curl @(
        '--disable', '--proto', $Protocols, '--tlsv1.2', '--fail', '--silent', '--show-error', '--location',
        '--connect-timeout', '20', '--speed-limit', '1000', '--speed-time', '60', '--retry', '2',
        '--retry-max-time', '60', '--write-out', '%{http_code}', '--output', $File, $Address) 1800
    if ($result.Code -ne 0) { Write-Line $result.Errors }
    @{ Complete = $result.Code -eq 0 -and $result.Output -eq '200'; Status = $result.Output }
}

# What to do when a download failed. A status below 400 means that no answer came,
# or only a part of it. Limited stands for GitHub's public interface, which counts
# the questions. A network that blocks an address often answers 403 as well.
function Get-Advice([string]$Status, [switch]$Limited) {
    if ($Status -notmatch '^[45]') {
        'Check that you are online, then run this again.'
    } elseif ($Limited -and $Status -in '403', '429') {
        'GitHub answers 60 such questions an hour for each internet address, and yours may have used them up.'
        'Wait an hour, then run this again. If that does not help, your network may block GitHub.'
    } elseif ($Status -eq '403') {
        'The answer was error 403. Your network may block that address. Run this again later, or use another network.'
    } else {
        "The answer was error $Status. Run this again later."
    }
}

function Get-NewestRelease($Place) {
    $file = Join-Path $Place.Work 'releases.json'
    $answer = Receive-File $Place $ReleaseList $file
    if (-not $answer.Complete) {
        Stop-Here (@('The list of releases could not be downloaded. Nothing was changed.') +
            (Get-Advice $answer.Status -Limited))
    }
    $newest = ''
    foreach ($match in [regex]::Matches([IO.File]::ReadAllText($file), '"tag_name": *"v([0-9.]+)"')) {
        $found = $match.Groups[1].Value
        if ((Test-Version $found) -and (-not $newest -or (Test-Newer $found $newest))) { $newest = $found }
    }
    if (-not $newest) { Stop-Here 'There is no release yet. Nothing was changed.' }
    $newest
}

# Unpacks a record from GitHub, which is stored in the Snappy format. That is a
# length, then pieces. Each piece is new text, or repeats a part of the text so far:
# https://github.com/google/snappy/blob/main/format_description.txt
function Expand-Record([byte[]]$Bytes) {
    $at = 0
    $total = 0
    $scale = 1
    do {
        $total += ($Bytes[$at] % 128) * $scale
        $scale *= 128
    } while ($Bytes[$at++] -ge 128)
    $text = New-Object Collections.Generic.List[byte]
    while ($at -lt $Bytes.Length) {
        $kind = $Bytes[$at] % 4
        $rest = [int64]($Bytes[$at++] -shr 2)
        # Up to four more bytes hold a longer length, or how far back the copy starts.
        $more = if ($kind) { @(1, 2, 4)[$kind - 1] } else { [Math]::Max(0, $rest - 59) }
        $number = [int64]0
        for ($i = 0; $i -lt $more; $i++) { $number += [int64]$Bytes[$at++] -shl (8 * $i) }
        if ($kind -eq 0) {
            $length = 1 + $(if ($more) { $number } else { $rest })
            if ($length -gt $Bytes.Length - $at) { throw 'a piece is too long' }
            for ($i = 0; $i -lt $length; $i++) { $text.Add($Bytes[$at++]) }
        } else {
            $length = $rest + 1
            if ($kind -eq 1) {
                $length = $rest % 8 + 4
                $number += ($rest -shr 3) * 256
            }
            if ($number -lt 1 -or $number -gt $text.Count) { throw 'a copy starts outside the text' }
            for ($i = 0; $i -lt $length; $i++) { $text.Add($text[$text.Count - $number]) }
        }
    }
    if ($text.Count -ne $total -or $at -ne $Bytes.Length) { throw 'the length is wrong' }
    , $text.ToArray()
}

# Decodes a value of a record, one character for each byte.
function Get-RecordValue([string]$Record, [string]$Name) {
    $text = [regex]::Match($Record, '"' + $Name + '": *"([A-Za-z0-9+/=]+)"').Groups[1].Value
    [Text.Encoding]::GetEncoding(28591).GetString([Convert]::FromBase64String($text))
}

# The SHA-256 of a file. Get-FileHash is missing in Windows PowerShell when a program
# that PowerShell 7 started, such as Sneck itself, starts this script. Such a program
# passes on the module folders of PowerShell 7.
function Get-Checksum([string]$File) {
    $hash = [Security.Cryptography.SHA256]::Create()
    $stream = [IO.File]::OpenRead($File)
    try { [BitConverter]::ToString($hash.ComputeHash($stream)).Replace('-', '') } finally {
        $stream.Dispose()
        $hash.Dispose()
    }
}

# True if a record says that this workflow built a file with this SHA-256. Its
# certificate holds a byte 86, the length of the workflow's address, the address.
function Test-Record([string]$Record, [string]$Digest, [string]$Signer) {
    (Get-RecordValue $Record 'payload').Contains('"sha256":"' + $Digest + '"') -and
        (Get-RecordValue $Record 'rawBytes').Contains([string][char]0x86 + [char]$Signer.Length + $Signer)
}

# The checksum comes from the same place as the download. Whoever can replace one
# can replace the other, so it proves only that the download is complete.
#
# GitHub also keeps records, called attestations, of which workflow built which
# file. This looks for one that says that the release workflow, started on main or
# by the tag of this version, built a file with this SHA-256. It trusts what GitHub
# answers. Only gh checks the signature of the record. Returns the workflow's
# address and leaves the record in record.json.
function Find-BuildRecord($Place, [string]$Wanted, [string]$Digest) {
    $list = Join-Path $Place.Work 'records.json'
    $answer = Receive-File $Place "$BuildRecords/sha256:${Digest}?predicate_type=provenance" $list
    $addresses = @()
    if ($answer.Complete) {
        $text = [IO.File]::ReadAllText($list).Replace('\u0026', '&')
        $addresses = [regex]::Matches($text, '"bundle_url": *"(http[^"\\]+)"') | ForEach-Object { $_.Groups[1].Value }
    } elseif ($answer.Status -ne '404') {
        # GitHub answers 404 for a repository without any record.
        Stop-Here (@("GitHub could not be asked who built Sneck $Wanted. Nothing was changed.") +
            (Get-Advice $answer.Status -Limited))
    }
    foreach ($address in $addresses) {
        $packed = Join-Path $Place.Work 'record.sn'
        $answer = Receive-File $Place $address $packed
        if (-not $answer.Complete) {
            Stop-Here (@("GitHub's record of who built Sneck $Wanted did not arrive. Nothing was changed.") +
                (Get-Advice $answer.Status))
        }
        try {
            $bytes = Expand-Record ([IO.File]::ReadAllBytes($packed))
        } catch {
            Stop-Here "GitHub's record of who built Sneck $Wanted cannot be read. Nothing was changed.",
                'Download this script again, in case GitHub changed the format. Then run it again.'
        }
        [IO.File]::WriteAllBytes((Join-Path $Place.Work 'record.json'), $bytes)
        $record = [Text.Encoding]::UTF8.GetString($bytes)
        foreach ($signer in "$ReleaseWorkflow@refs/heads/main", "$ReleaseWorkflow@refs/tags/v$Wanted") {
            if (Test-Record $record $Digest $signer) { return $signer }
        }
    }
    Stop-Here "GitHub has no record that the release workflow of $Repository built this download.",
        'Do not use it. Nothing was changed.'
}

# GitHub's own tool also checks the signature of the record, without signing in.
function Confirm-WithGitHubTool($Place, [string]$File, [string]$Signer) {
    $tool = Get-Command gh -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $tool) { return }
    $keys = Invoke-Program $tool.Source @(
        'attestation', 'trusted-root', '--hostname', 'github.com', '--verify-only') 300
    if ($keys.Code -ne 0) {
        Stop-Here 'The signature of that record could not be checked, because gh did not get the keys for that.',
            'Nothing was changed. Check that you are online and that gh is up to date, then run this again.',
            $keys.Output, $keys.Errors
    }
    $result = Invoke-Program $tool.Source @(
        'attestation', 'verify', $File, '--hostname', 'github.com', '--repo', $Repository,
        '--cert-identity', $Signer, '--bundle', (Join-Path $Place.Work 'record.json')) 300
    if ($result.Code -ne 0) {
        Stop-Here 'gh does not confirm that record. Do not use this download. Nothing was changed.',
            $result.Output, $result.Errors
    }
    Write-Line "GitHub's gh tool confirmed the signature of that record."
}

# Downloads, checks and unpacks a release. Returns the folder with the new copy.
function Get-Release($Place, [string]$Wanted) {
    $name = "sneck-$Wanted-windows-x64.zip"
    Write-Line "Downloading Sneck $Wanted."
    $sums = Join-Path $Place.Work 'SHA256SUMS'
    if (-not (Receive-File $Place "$ReleaseFiles/v$Wanted/SHA256SUMS" $sums).Complete) {
        Stop-Here "Sneck $Wanted could not be downloaded. Nothing was changed.",
            'Check that this release exists and that you are online, then run this again.'
    }
    $line = '(?m)^([0-9a-f]{64}) [ *]' + [regex]::Escape($name) + '\r?$'
    $expected = [regex]::Match([IO.File]::ReadAllText($sums), $line).Groups[1].Value
    if (-not $expected) { Stop-Here "Release $Wanted has no checksum for $name. Nothing was changed." }
    $signer = Find-BuildRecord $Place $Wanted $expected

    $file = Join-Path $Place.Work $name
    if (-not (Receive-File $Place "$ReleaseFiles/v$Wanted/$name" $file).Complete) {
        Stop-Here 'The download stopped before it was complete. Nothing was changed. Run this again.'
    }
    if ((Get-Checksum $file) -ne $expected) {
        Stop-Here 'The download does not match its checksum, so it was thrown away. Nothing was changed.'
    }
    Write-Line "The download is complete. GitHub's records say that the release workflow of $Repository built it."
    Confirm-WithGitHubTool $Place $file $signer

    $new = Join-Path $Place.Work 'new'
    try {
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [IO.Compression.ZipFile]::ExtractToDirectory($file, $new)
    } catch {
        Stop-Here 'The download could not be unpacked. Nothing was changed.'
    }
    foreach ($program in 'sneck.exe', 'node.exe') {
        if (-not (Test-Path -LiteralPath (Join-Path $new $program))) {
            Stop-Here "The download is not Sneck $Wanted. Nothing was changed."
        }
    }
    [IO.File]::WriteAllText((Join-Path $new 'version.txt'), $Wanted)
    $new
}

# --- Start menu ---

# Windows shows notifications of a program without a package only if a Start menu
# shortcut carries its app id. The activator id lets Windows call Sneck when a
# notification is clicked. These are the documented interfaces of the shell, and
# their methods must stay in this order.
$ShortcutCode = @'
using System;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
using System.Text;

namespace Sneck
{
    [ComImport, Guid("00021401-0000-0000-C000-000000000046")]
    internal class ShellLink { }

    [ComImport, Guid("000214F9-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    internal interface IShellLinkW
    {
        void GetPath([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder file, int size, IntPtr data, uint flags);
        void GetIDList(out IntPtr list);
        void SetIDList(IntPtr list);
        void GetDescription([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder text, int size);
        void SetDescription([MarshalAs(UnmanagedType.LPWStr)] string text);
        void GetWorkingDirectory([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder folder, int size);
        void SetWorkingDirectory([MarshalAs(UnmanagedType.LPWStr)] string folder);
        void GetArguments([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder arguments, int size);
        void SetArguments([MarshalAs(UnmanagedType.LPWStr)] string arguments);
        void GetHotkey(out short hotkey);
        void SetHotkey(short hotkey);
        void GetShowCmd(out int command);
        void SetShowCmd(int command);
        void GetIconLocation([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder path, int size, out int index);
        void SetIconLocation([MarshalAs(UnmanagedType.LPWStr)] string path, int index);
        void SetRelativePath([MarshalAs(UnmanagedType.LPWStr)] string path, uint reserved);
        void Resolve(IntPtr window, uint flags);
        void SetPath([MarshalAs(UnmanagedType.LPWStr)] string file);
    }

    [StructLayout(LayoutKind.Sequential, Pack = 4)]
    internal struct PropertyKey
    {
        public Guid Format;
        public uint Id;
    }

    // PROPVARIANT is 24 bytes in a 64-bit process.
    [StructLayout(LayoutKind.Explicit, Size = 24)]
    internal struct PropertyValue
    {
        [FieldOffset(0)] public ushort Type;
        [FieldOffset(8)] public IntPtr Pointer;
    }

    [ComImport, Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    internal interface IPropertyStore
    {
        void GetCount(out uint count);
        void GetAt(uint index, out PropertyKey key);
        void GetValue(ref PropertyKey key, out PropertyValue value);
        void SetValue(ref PropertyKey key, ref PropertyValue value);
        void Commit();
    }

    public static class Shortcut
    {
        private const ushort Text = 31; // VT_LPWSTR
        private const ushort Id = 72; // VT_CLSID
        private static readonly Guid AppUserModel = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3");
        private const uint AppUserModelId = 5;
        private const uint AppUserModelToastActivator = 26;

        [DllImport("ole32.dll", PreserveSig = false)]
        private static extern void PropVariantClear(ref PropertyValue value);

        private static PropertyKey Key(uint id)
        {
            PropertyKey key = new PropertyKey();
            key.Format = AppUserModel;
            key.Id = id;
            return key;
        }

        private static void Set(IPropertyStore store, uint id, ushort type, IntPtr pointer)
        {
            PropertyKey key = Key(id);
            PropertyValue value = new PropertyValue();
            value.Type = type;
            value.Pointer = pointer;
            try { store.SetValue(ref key, ref value); }
            finally { PropVariantClear(ref value); }
        }

        public static void Save(string shortcut, string program, string folder, string appId, string activator)
        {
            IShellLinkW link = (IShellLinkW)new ShellLink();
            link.SetPath(program);
            link.SetWorkingDirectory(folder);
            link.SetIconLocation(program, 0);

            IPropertyStore store = (IPropertyStore)link;
            Set(store, AppUserModelId, Text, Marshal.StringToCoTaskMemUni(appId));
            byte[] bytes = new Guid(activator).ToByteArray();
            IntPtr memory = Marshal.AllocCoTaskMem(bytes.Length);
            Marshal.Copy(bytes, 0, memory, bytes.Length);
            Set(store, AppUserModelToastActivator, Id, memory);
            store.Commit();
            ((IPersistFile)link).Save(shortcut, true);
        }

        // Returns the program, its folder, the app id and the activator of a shortcut.
        public static string[] Read(string shortcut)
        {
            IShellLinkW link = (IShellLinkW)new ShellLink();
            ((IPersistFile)link).Load(shortcut, 0);
            StringBuilder program = new StringBuilder(1024);
            link.GetPath(program, program.Capacity, IntPtr.Zero, 0);
            StringBuilder folder = new StringBuilder(1024);
            link.GetWorkingDirectory(folder, folder.Capacity);

            IPropertyStore store = (IPropertyStore)link;
            string[] result = new string[] { program.ToString(), folder.ToString(), "", "" };
            PropertyKey key = Key(AppUserModelId);
            PropertyValue value;
            store.GetValue(ref key, out value);
            if (value.Type == Text) { result[2] = Marshal.PtrToStringUni(value.Pointer); }
            PropVariantClear(ref value);

            key = Key(AppUserModelToastActivator);
            store.GetValue(ref key, out value);
            if (value.Type == Id)
            {
                byte[] bytes = new byte[16];
                Marshal.Copy(value.Pointer, bytes, 0, bytes.Length);
                result[3] = new Guid(bytes).ToString();
            }
            PropVariantClear(ref value);
            return result;
        }
    }
}
'@

# Windows locks the folder that a program runs in, and programs that Sneck opens
# inherit it. So Sneck runs in your home folder. In its own folder, any program it
# opened could block the next update.
function Set-Shortcut($Place) {
    $wanted = @((Join-Path $Place.App 'sneck.exe'), (Get-HomeFolder), $AppId, $ToastActivator)
    try {
        if (-not ('Sneck.Shortcut' -as [type])) { Add-Type -TypeDefinition $ShortcutCode }
        if ((Test-Path -LiteralPath $Place.Shortcut) -and
            -not (Compare-Object ([Sneck.Shortcut]::Read($Place.Shortcut)) $wanted -SyncWindow 0)) { return }
        [Sneck.Shortcut]::Save($Place.Shortcut, $wanted[0], $wanted[1], $wanted[2], $wanted[3])
    } catch {
        Write-Line "The Start menu shortcut could not be written: $($_.Exception.GetBaseException().Message)"
        Write-Line 'Sneck works without it, but Windows will not show its notifications. Run this again to retry.'
    }
}

# --- The two things this script can do ---

# After a new copy did not stay open. This always ends the script.
function Stop-AndPutBack($Place) {
    $failed = Get-CopyVersion $Place.App
    $null = Close-Sneck $Place
    try {
        Undo-Replacement $Place
    } catch {
        Stop-Refused $Place "Sneck $failed did not stay open, and Windows did not let this script take it away." `
            $_.Exception.GetBaseException().Message
    }
    $installed = Get-CopyVersion $Place.App
    if (-not $installed) { Stop-Here "Sneck $failed did not stay open, so it was removed again." }
    if (Start-Sneck $Place) {
        Stop-Here "Sneck $failed did not stay open, so version $installed was put back.",
            "If $failed changed how your data is stored, $installed says so and leaves it alone."
    }
    Stop-Here "Sneck $failed did not stay open, so version $installed was put back.",
        'That one did not stay open either.'
}

# If the run before was stopped while it waited, nobody knows whether the new
# copy works. Find out first, because an update would keep it as the previous one.
function Complete-LastRun($Place) {
    Write-Line 'The last run was stopped before it had seen Sneck stay open.'
    if (-not (Start-Sneck $Place)) { Stop-AndPutBack $Place }
    Confirm-Replacement $Place
    Set-Shortcut $Place
}

function Update-Sneck($Place, [string]$Wanted) {
    $installed = Get-CopyVersion $Place.App
    $newest = ''
    if (-not $Wanted) {
        $newest = Get-NewestRelease $Place
        $Wanted = $newest
    }
    $result = "Sneck $Wanted is already installed."
    if ($newest -and $installed -and (Test-Newer $installed $newest)) {
        $result = "Sneck $installed is installed, and the newest release is $newest."
        $Wanted = $installed
    }
    if ($installed -eq $Wanted) {
        if (-not (Get-StartProblem $Place.App $installed $Place.Work)) {
            Set-Shortcut $Place
            if (-not (Test-Running $Place) -and -not (Start-Sneck $Place)) {
                Stop-Here "Sneck $Wanted is installed, but it does not stay open.",
                    'To go back to the version before, if there is one, run this again with -Back.'
            }
            Write-Line "$result Nothing to do."
            return
        }
        Write-Line "The installed copy of Sneck $Wanted is damaged, so it is installed again."
    }

    $new = Get-Release $Place $Wanted
    Assert-Starts $new $Wanted $Place.Work

    # A damaged copy must not push out the previous one, which may be the last that
    # works.
    if ((Test-Path -LiteralPath $Place.App) -and (Get-StartProblem $Place.App $installed $Place.Work)) {
        $wasRunning = Close-Sneck $Place $new
        try {
            Undo-Replacement $Place
        } catch {
            Stop-Refused $Place 'The damaged copy of Sneck could not be taken away.' `
                $_.Exception.GetBaseException().Message $wasRunning
        }
        $installed = Get-CopyVersion $Place.App
    }
    Switch-Folders $Place 'update' $new
    if (-not (Start-Sneck $Place)) { Stop-AndPutBack $Place }
    Confirm-Replacement $Place
    Set-Shortcut $Place
    Write-Line "Sneck $Wanted is installed and running."
    if ($installed) { Write-Line "Version $installed was kept. To go back to it, run this again with -Back." }
    if ((Get-SmartAppControl) -eq 'evaluation') {
        Write-Line 'Smart App Control is still watching this PC and may turn itself on later. If Sneck'
        Write-Line 'then stops opening, see docs/install.md.'
    }
}

function Restore-Previous($Place) {
    if (-not (Test-Path -LiteralPath $Place.Previous)) {
        Stop-Here 'There is no previous version to go back to. Nothing was changed.'
    }
    $installed = Get-CopyVersion $Place.App
    $older = Get-CopyVersion $Place.Previous
    Assert-Starts $Place.Previous $older $Place.Work
    Switch-Folders $Place 'back' $Place.Aside
    if (-not (Start-Sneck $Place)) { Stop-AndPutBack $Place }
    Confirm-Replacement $Place
    Write-Line "Sneck $older is running again. Version $installed was kept, and -Back returns to it."
    Write-Line "If $installed changed how your data is stored, $older says so and leaves it alone."
}

function Install-Sneck([string]$Wanted, [bool]$GoBack) {
    $Wanted = $Wanted -creplace '\Av', ''
    if ($Wanted -and -not (Test-Version $Wanted)) { Stop-Here 'A version looks like 0.2.0.' }
    Assert-Computer

    # Windows locks the current folder of a program. It must not be Sneck's.
    [Environment]::CurrentDirectory = Get-HomeFolder
    $folders = Get-Folders
    $base = Join-Path $folders.Programs 'Sneck'
    $Place = @{
        App = Join-Path $base 'app'
        Previous = Join-Path $base 'previous'
        Aside = Join-Path $base 'aside'
        Unconfirmed = Join-Path $base 'unconfirmed'
        # A new name each time, so that a file that is still in use never blocks a run.
        Work = Join-Path $base ('work-' + [IO.Path]::GetRandomFileName())
        Shortcut = Join-Path $folders.StartMenu 'Sneck.lnk'
        Curl = $folders.Curl
    }
    $null = New-Item -ItemType Directory -Force -Path $base
    try {
        # Windows closes this file when the script ends in any way.
        $lock = [IO.File]::Open((Join-Path $base 'install.lock'), 'OpenOrCreate', 'ReadWrite', 'None')
    } catch [IO.IOException] {
        Stop-Here 'Another installation is still running. Wait for it, then run this again.'
    }
    try {
        foreach ($folder in [IO.Directory]::GetDirectories($base, 'work-*')) { Remove-Folder $folder }
        $null = New-Item -ItemType Directory -Path $Place.Work
        try {
            Repair-Folders $Place
        } catch {
            Stop-Refused $Place 'A replacement that was interrupted could not be repaired.' `
                $_.Exception.GetBaseException().Message
        }
        if (Test-Path -LiteralPath $Place.Unconfirmed) { Complete-LastRun $Place }
        if ($GoBack) { Restore-Previous $Place } else { Update-Sneck $Place $Wanted }
    } finally {
        Remove-Folder $Place.Work
        if (Test-Path -LiteralPath $Place.Unconfirmed) {
            Write-Line 'This stopped before it had seen Sneck stay open. Run it again to finish.'
        }
        $lock.Dispose()
    }
}

# Dot-sourcing this file defines the functions without running them, for the tests.
if ($MyInvocation.InvocationName -ne '.') {
    try {
        Install-Sneck $Version $Back.IsPresent
    } catch {
        Write-Host ''
        Write-Host $_.Exception.Message
        exit 1
    }
}
