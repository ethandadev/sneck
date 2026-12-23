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

function Start-App([string]$Program) {
    Start-Process -FilePath $Program -WorkingDirectory ([Environment]::GetFolderPath('UserProfile'))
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

# Reads the version that the installer wrote next to a copy.
function Get-CopyVersion([string]$Folder) {
    $file = Join-Path $Folder 'version.txt'
    if (Test-Path -LiteralPath $file) { ([IO.File]::ReadAllText($file)).Trim() } else { '' }
}

# A virus scanner can hold a new file for a moment, so a refused rename is tried
# again for a few seconds. Move fails if the target exists, and never merges.
function Rename-Folder([string]$From, [string]$To) {
    for ($try = 1; ; $try++) {
        try {
            [IO.Directory]::Move($From, $To)
            return
        } catch {
            if ($try -ge 20) { throw }
            Start-Sleep -Milliseconds 250
        }
    }
}

function Remove-Folder([string]$Folder) {
    if (Test-Path -LiteralPath $Folder) {
        Remove-Item -LiteralPath $Folder -Recurse -Force
    }
}

# --- Replacing ---

# Finishes or undoes a replacement that stopped halfway, whatever the step was.
# Replacing is three renames: previous to aside, app to previous, new to app.
# Going back is: app to aside, previous to app, aside to previous.
function Repair-Folders($Place) {
    foreach ($source in $Place.Previous, $Place.Aside) {
        if (-not (Test-Path -LiteralPath $Place.App) -and (Test-Path -LiteralPath $source)) {
            Rename-Folder $source $Place.App
        }
    }
    if (Test-Path -LiteralPath $Place.Aside) {
        if (Test-Path -LiteralPath $Place.Previous) {
            Remove-Folder $Place.Aside
        } else {
            Rename-Folder $Place.Aside $Place.Previous
        }
    }
}

# Does the renames in order. If one fails, or Ctrl+C arrives, it takes back the
# ones before it, and starts Sneck again if it was running.
function Switch-Folders($Place, [object[]]$Moves, [bool]$WasRunning) {
    $finished = $false
    $done = New-Object Collections.Stack
    try {
        foreach ($move in $Moves) {
            if (Test-Path -LiteralPath $move[0]) {
                Rename-Folder $move[0] $move[1]
                $done.Push($move)
            }
        }
        $finished = $true
    } catch {
        Stop-Here "Windows did not let this script replace Sneck. Nothing was changed.",
            "Close programs that may use its folder, then run this again.",
            $_.Exception.GetBaseException().Message
    } finally {
        if (-not $finished) {
            foreach ($move in $done) { Rename-Folder $move[1] $move[0] }
            if ($WasRunning) { $null = Start-Sneck $Place }
        }
    }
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

# Returns whether it was running.
function Close-Sneck($Place) {
    if (-not (Test-Running $Place)) { return $false }
    Write-Line 'Closing Sneck.'
    $null = Invoke-Program (Join-Path $Place.App 'sneck.exe') @('--quit') 30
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

# Proves that a copy can run here, before it replaces anything.
function Assert-Starts([string]$Folder, [string]$Expected, [string]$Work) {
    $sneck = Invoke-Program (Join-Path $Folder 'sneck.exe') @('--version') 60
    $check = Join-Path $Work 'check.cjs'
    [IO.File]::WriteAllText($check, 'console.log(process.versions.node.length > 0 && 6 * 7);')
    $node = Invoke-Program (Join-Path $Folder 'node.exe') @($check) 60
    if ($sneck.Output -eq $Expected -and $node.Output -eq '42') { return }

    $lines = @("Sneck $Expected does not start on this PC. Nothing was changed.")
    foreach ($result in $sneck, $node) { if ($result.Errors) { $lines += $result.Errors } }
    if ((Get-SmartAppControl) -eq 'on') {
        $lines += 'Smart App Control is on, and it blocks programs that are not signed, such as Sneck.'
        $lines += 'It has no exception for a single program. docs/install.md lists what you can choose.'
    }
    Stop-Here $lines
}

function Receive-File($Place, [string]$Address, [string]$File) {
    $result = Invoke-Program $Place.Curl @(
        '--proto', $Protocols, '--tlsv1.2', '--fail', '--silent', '--show-error', '--location',
        '--connect-timeout', '20', '--speed-limit', '1000', '--speed-time', '60', '--retry', '2',
        '--output', $File, $Address) 1800
    if ($result.Code -ne 0) { Write-Line $result.Errors }
    $result.Code -eq 0
}

function Get-NewestRelease($Place) {
    $file = Join-Path $Place.Work 'releases.json'
    if (-not (Receive-File $Place $ReleaseList $file)) {
        Stop-Here 'The list of releases could not be downloaded. Nothing was changed. Try again later.'
    }
    $newest = ''
    foreach ($match in [regex]::Matches([IO.File]::ReadAllText($file), '"tag_name": *"v([0-9.]+)"')) {
        $found = $match.Groups[1].Value
        if ((Test-Version $found) -and (-not $newest -or (Test-Newer $found $newest))) { $newest = $found }
    }
    if (-not $newest) { Stop-Here 'There is no release yet. Nothing was changed.' }
    $newest
}

# The checksum proves that the download is complete. Who built it is proved by
# GitHub's attestation, and only GitHub's own tool can check that.
function Assert-Origin([string]$File) {
    $tool = Get-Command gh -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $tool -or (Invoke-Program $tool.Source @('auth', 'status') 60).Code -ne 0) {
        Write-Line "The checksum is right. To also check who built it, install GitHub's gh tool and sign in."
        return
    }
    $result = Invoke-Program $tool.Source @(
        'attestation', 'verify', $File, '--repo', $Repository,
        '--signer-workflow', "$Repository/.github/workflows/release.yml") 300
    if ($result.Code -ne 0) {
        Stop-Here 'GitHub does not confirm that its workflow built this download. Nothing was changed.',
            $result.Output, $result.Errors
    }
    Write-Line 'The checksum is right, and GitHub confirms that the release workflow built it.'
}

# Downloads, checks and unpacks a release. Returns the folder with the new copy.
function Get-Release($Place, [string]$Wanted) {
    $name = "sneck-$Wanted-windows-x64.zip"
    Write-Line "Downloading Sneck $Wanted."
    $sums = Join-Path $Place.Work 'SHA256SUMS'
    if (-not (Receive-File $Place "$ReleaseFiles/v$Wanted/SHA256SUMS" $sums)) {
        Stop-Here "Sneck $Wanted could not be downloaded. Nothing was changed.",
            'Check that this release exists and that you are online, then run this again.'
    }
    $line = '(?m)^([0-9a-f]{64}) [ *]' + [regex]::Escape($name) + '\r?$'
    $expected = [regex]::Match([IO.File]::ReadAllText($sums), $line).Groups[1].Value
    if (-not $expected) { Stop-Here "Release $Wanted has no checksum for $name. Nothing was changed." }

    $file = Join-Path $Place.Work $name
    if (-not (Receive-File $Place "$ReleaseFiles/v$Wanted/$name" $file)) {
        Stop-Here 'The download stopped before it was complete. Nothing was changed. Run this again.'
    }
    if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $expected) {
        Stop-Here 'The download does not match its checksum, so it was thrown away. Nothing was changed.'
    }
    Assert-Origin $file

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

        // Returns the program, the app id and the activator that a shortcut names.
        public static string[] Read(string shortcut)
        {
            IShellLinkW link = (IShellLinkW)new ShellLink();
            ((IPersistFile)link).Load(shortcut, 0);
            StringBuilder program = new StringBuilder(1024);
            link.GetPath(program, program.Capacity, IntPtr.Zero, 0);

            IPropertyStore store = (IPropertyStore)link;
            string[] result = new string[] { program.ToString(), "", "" };
            PropertyKey key = Key(AppUserModelId);
            PropertyValue value;
            store.GetValue(ref key, out value);
            if (value.Type == Text) { result[1] = Marshal.PtrToStringUni(value.Pointer); }
            PropVariantClear(ref value);

            key = Key(AppUserModelToastActivator);
            store.GetValue(ref key, out value);
            if (value.Type == Id)
            {
                byte[] bytes = new byte[16];
                Marshal.Copy(value.Pointer, bytes, 0, bytes.Length);
                result[2] = new Guid(bytes).ToString();
            }
            PropVariantClear(ref value);
            return result;
        }
    }
}
'@

function Set-Shortcut($Place) {
    $program = Join-Path $Place.App 'sneck.exe'
    $wanted = @($program, $AppId, $ToastActivator)
    try {
        if (-not ('Sneck.Shortcut' -as [type])) { Add-Type -TypeDefinition $ShortcutCode }
        if ((Test-Path -LiteralPath $Place.Shortcut) -and
            -not (Compare-Object ([Sneck.Shortcut]::Read($Place.Shortcut)) $wanted -SyncWindow 0)) { return }
        [Sneck.Shortcut]::Save($Place.Shortcut, $program, $Place.App, $AppId, $ToastActivator)
    } catch {
        Write-Line "The Start menu shortcut could not be written: $($_.Exception.GetBaseException().Message)"
        Write-Line 'Sneck works without it, but Windows will not show its notifications. Run this again to retry.'
    }
}

# --- The two things this script can do ---

function Update-Sneck($Place, [string]$Wanted) {
    $installed = Get-CopyVersion $Place.App
    if (-not $Wanted) {
        $Wanted = Get-NewestRelease $Place
        if ($installed -and (Test-Newer $installed $Wanted)) {
            Write-Line "Sneck $installed is installed, and the newest release is $Wanted. Nothing to do."
            return
        }
    }
    if ($installed -eq $Wanted) {
        Set-Shortcut $Place
        Write-Line "Sneck $Wanted is already installed. Nothing to do."
        return
    }

    $new = Get-Release $Place $Wanted
    Assert-Starts $new $Wanted $Place.Work
    $wasRunning = Close-Sneck $Place
    Switch-Folders $Place @(
        @($Place.Previous, $Place.Aside), @($Place.App, $Place.Previous), @($new, $Place.App)) $wasRunning
    if (Start-Sneck $Place) {
        Remove-Folder $Place.Aside
        Set-Shortcut $Place
        Write-Line "Sneck $Wanted is installed and running."
        if ($installed) { Write-Line "Version $installed was kept. To go back to it, run this again with -Back." }
        if ((Get-SmartAppControl) -eq 'evaluation') {
            Write-Line 'Smart App Control is still watching this PC and may turn itself on later. If Sneck'
            Write-Line 'then stops opening, see docs/install.md.'
        }
        return
    }

    $null = Close-Sneck $Place
    Rename-Folder $Place.App (Join-Path $Place.Work 'failed')
    Repair-Folders $Place
    if (-not $installed) { Stop-Here "Sneck $Wanted did not stay open, so it was removed again." }
    $null = Start-Sneck $Place
    Stop-Here "Sneck $Wanted did not stay open, so version $installed was put back."
}

function Restore-Previous($Place) {
    if (-not (Test-Path -LiteralPath $Place.Previous)) {
        Stop-Here 'There is no previous version to go back to. Nothing was changed.'
    }
    $installed = Get-CopyVersion $Place.App
    $older = Get-CopyVersion $Place.Previous
    Assert-Starts $Place.Previous $older $Place.Work
    $moves = @(
        @($Place.App, $Place.Aside), @($Place.Previous, $Place.App), @($Place.Aside, $Place.Previous))
    Switch-Folders $Place $moves (Close-Sneck $Place)
    if (Start-Sneck $Place) {
        Write-Line "Sneck $older is running again. Version $installed was kept, and -Back returns to it."
        Write-Line "If $installed changed how your data is stored, $older says so and leaves it alone."
        return
    }
    Switch-Folders $Place $moves (Close-Sneck $Place)
    $null = Start-Sneck $Place
    Stop-Here "Sneck $older did not stay open, so version $installed was put back."
}

function Install-Sneck([string]$Wanted, [bool]$GoBack) {
    $Wanted = $Wanted -creplace '\Av', ''
    if ($Wanted -and -not (Test-Version $Wanted)) { Stop-Here 'A version looks like 0.2.0.' }
    Assert-Computer

    $folders = Get-Folders
    $base = Join-Path $folders.Programs 'Sneck'
    $Place = @{
        App = Join-Path $base 'app'
        Previous = Join-Path $base 'previous'
        Aside = Join-Path $base 'aside'
        Work = Join-Path $base 'work'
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
        Repair-Folders $Place
        Remove-Folder $Place.Work
        $null = New-Item -ItemType Directory -Path $Place.Work
        if ($GoBack) { Restore-Previous $Place } else { Update-Sneck $Place $Wanted }
    } finally {
        Remove-Folder $Place.Work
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
