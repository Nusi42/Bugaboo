//! The helpers of the two scripts of the try-out, after the facts of the run and before its steps
//! (`steps.rs`). They find the folders the system names (the program folder of Windows, the
//! folder systemd names for the state of services), run the program and log what it says, wait
//! until the server answers or the service is in a state, and write each step's result.

/// PowerShell, for Windows Sandbox. The script lies in the results folder; the release folder and
/// the folder of the previous program are mapped beside it.
pub(super) const POWERSHELL: &str = r#"param([switch]$CloseWhenDone)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$Here = $PSScriptRoot
$Release = Join-Path (Split-Path $Here) $Release
$Previous = Join-Path (Split-Path $Here) $Previous
$Install = Join-Path $env:ProgramFiles $Name
$Program = Join-Path $Install $InstalledName
$Settings = Join-Path $Install 'bugaboo.toml'
$Data = Join-Path $Install 'data'
$Next = Join-Path $Release $NextProgram
$PreviousProgram = Join-Path $Previous $PreviousProgram
$Url = "https://127.0.0.1:$Port$Health"
$ResultsPath = Join-Path $Here $ResultsFile
$LogPath = Join-Path $Here $LogFile
Set-Content -Path $ResultsPath -Value @() -Encoding utf8
Set-Content -Path $LogPath -Value @() -Encoding utf8

function Note([string]$Line) { Add-Content -Path $ResultsPath -Value $Line -Encoding utf8 }
# What a failed run leaves for finding its cause, since the sandbox is gone afterwards: every log
# file of the data folder, the rights of everything in it, the service's exit codes, and the
# entries of the Application and System event logs of the last hour.
# Switches on the backup right (SeBackupPrivilege) of this process only, so the evidence can read
# the access lists of files private to the service; nothing on disk changes.
function EnableBackupRight {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class BackupRight {
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("advapi32.dll", SetLastError = true, CharSet = CharSet.Unicode)] static extern bool LookupPrivilegeValue(string system, string name, out long luid);
    [DllImport("advapi32.dll", SetLastError = true)] static extern bool AdjustTokenPrivileges(IntPtr token, bool disableAll, ref Privilege state, int length, IntPtr previous, IntPtr returned);
    [DllImport("kernel32.dll")] static extern IntPtr GetCurrentProcess();
    [StructLayout(LayoutKind.Sequential, Pack = 1)] struct Privilege { public int Count; public long Luid; public int Attributes; }
    public static bool On() {
        IntPtr token;
        if (!OpenProcessToken(GetCurrentProcess(), 0x28, out token)) { return false; }
        var state = new Privilege { Count = 1, Attributes = 2 };
        if (!LookupPrivilegeValue(null, "SeBackupPrivilege", out state.Luid)) { return false; }
        return AdjustTokenPrivileges(token, false, ref state, 0, IntPtr.Zero, IntPtr.Zero);
    }
}
"@
    [void][BackupRight]::On()
}
function KeepEvidence {
    # The tools below write to their error stream as well; none of it may end the run here.
    $ErrorActionPreference = 'Continue'
    $evidence = Join-Path $Here 'evidence'
    New-Item -ItemType Directory -Force -Path $evidence | Out-Null
    # The data folder is the service's own, so its files are copied in backup mode (`/B`), which
    # an administrator may use whatever the rights of the files say.
    if (Test-Path $Data) {
        & robocopy.exe $Data $evidence '*.log*' /S /B /R:0 /W:0 /NP /NJH /NJS | Out-Null
        & icacls.exe $Data /T /C 2>&1 | Out-File (Join-Path $evidence 'rights.txt') -Encoding utf8
        # The files of the folders private to the service cannot be listed by `icacls`, so their
        # owners and access lists are read with the backup right of this process switched on,
        # which reads whatever a file's access list says and changes nothing on disk.
        EnableBackupRight
        $names = & robocopy.exe $Data 'NUL' /L /E /B /FP /NC /NS /NDL /NJH /NJS /R:0 /W:0
        $names | ForEach-Object { $_.Trim() } | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } |
            ForEach-Object {
                try {
                    $acl = Get-Acl -LiteralPath $_
                    "$_`n  owner: $($acl.Owner)`n$(($acl.Access | ForEach-Object { "  $($_.IdentityReference) $($_.AccessControlType) $($_.FileSystemRights) inherited=$($_.IsInherited)" }) -join "`n")"
                } catch { "${_}: $($_.Exception.Message)" }
            } | Out-File (Join-Path $evidence 'file-rights.txt') -Encoding utf8
    }
    Get-CimInstance Win32_Service -Filter "Name='$Name'" -ErrorAction SilentlyContinue |
        Select-Object State, ExitCode, ServiceSpecificExitCode, ProcessId |
        Format-List | Out-File (Join-Path $evidence 'service.txt') -Encoding utf8
    foreach ($log in 'Application', 'System') {
        & wevtutil.exe qe $log '/q:*[System[TimeCreated[timediff(@SystemTime) <= 3600000]]]' /f:text /rd:true |
            Out-File (Join-Path $evidence "events-$log.txt") -Encoding utf8
    }
}
function Finish([bool]$Ok) {
    # The host ends the sandbox once the last line is written, so the evidence comes first.
    if ($Ok) { Note $Passed } else { KeepEvidence; Note 'failed' }
    if ($CloseWhenDone) { shutdown.exe /s /t 0 }
    exit ([int](-not $Ok))
}
function Must([bool]$Holds, [string]$Why) { if (-not $Holds) { throw $Why } }
function Run {
    $exe = $args[0]
    $rest = @($args | Select-Object -Skip 1)
    $old = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $out = (& $exe @rest 2>&1 | ForEach-Object { "$_" }) -join "`n"
    $code = $LASTEXITCODE
    $ErrorActionPreference = $old
    Add-Content -Path $LogPath -Value "> $exe $($rest -join ' ')`n$out" -Encoding utf8
    if ($code -ne 0) { throw "$exe $($rest -join ' ') ended with $code`: $out" }
    $out.Trim()
}
function Status { Run $Program service status }
function WaitStatus([string]$Want, [int]$Seconds) {
    $until = (Get-Date).AddSeconds($Seconds)
    do { $now = Status; if ($now -eq $Want) { return }; Start-Sleep 2 } while ((Get-Date) -lt $until)
    throw "the service stayed: $now"
}
function Answers([int]$Seconds) {
    $until = (Get-Date).AddSeconds($Seconds)
    do {
        $code = & curl.exe -k -s -o NUL -w '%{http_code}' $Url
        if ($code -eq '200') { return }
        Start-Sleep 2
    } while ((Get-Date) -lt $until)
    throw "no answer on $Url"
}
# The group every service account belongs to (NT AUTHORITY\SERVICE). Denying it to add files
# and folders in one folder, without handing the entry on, stops the service there and leaves
# the install's own `icacls /T` working; an entry for the service's own SID would be replaced by
# the install's grant to it.
$ServiceGroup = '*S-1-5-6'
# The signed-in accounts (NT AUTHORITY\Authenticated Users), which a folder made directly on the
# system drive lets change what is in it: the install must refuse a program folder they may change.
$SignedIn = '*S-1-5-11'
function ServicePid { [int](Get-CimInstance Win32_Service -Filter "Name='$Name'").ProcessId }
function Step([string]$Id, [scriptblock]$Body) {
    $script:Skipped = $null
    try { & $Body | Out-Null } catch { Note "failed ${Id}: $($_.Exception.Message)"; Finish $false }
    if ($script:Skipped) { Note "skipped ${Id}: $script:Skipped" } else { Note "ok $Id" }
}
"#;

/// bash, for WSL, run as root with the release folder and the folder of the previous program as
/// the facts name them. The program goes into the folder systemd names for the state of system
/// services, outside every home folder, which the unit hides.
pub(super) const BASH: &str = r#"set -u
here="$(cd "$(dirname "$0")" && pwd)"
unit="$name"
install="$(systemd-path system-state-private)/bugaboo"
program="$install/$installed_name"
settings="$install/bugaboo.toml"
data="$install/data"
next="$release/$next_program"
previous_program="$previous/$previous_program"
url="https://127.0.0.1:$port$health"
results="$here/$results_file"
log="$here/$log_file"
: >"$results"
: >"$log"

note() { printf '%s\n' "$1" >>"$results"; }
finish() { note "$1"; if [ "$1" = "$passed" ]; then exit 0; else exit 1; fi; }
skip() { printf '%s' "$1" >"$here/skipped"; }
status() { "$program" service status; }
main_pid() { systemctl show "$unit" --property=MainPID --value; }
wait_status() {
    until=$((SECONDS + $2))
    while :; do
        now="$(status 2>&1 || true)"
        [ "$now" = "$1" ] && return 0
        [ "$SECONDS" -ge "$until" ] && { echo "the service stayed: $now" >&2; return 1; }
        sleep 2
    done
}
answers() {
    until=$((SECONDS + $1))
    while :; do
        code="$(curl -k -s -o "$here/answer.txt" -w '%{http_code}' "$url" || true)"
        [ "$code" = 200 ] && return 0
        [ "$SECONDS" -ge "$until" ] && { echo "no answer on $url" >&2; return 1; }
        sleep 2
    done
}
step() {
    rm -f "$here/skipped"
    ( set -e; "$2" ) >"$here/step.txt" 2>&1
    code=$?
    { printf '== %s\n' "$1"; cat "$here/step.txt"; } >>"$log"
    if [ "$code" -ne 0 ]; then
        note "failed $1: $(tail -n 3 "$here/step.txt" | tr '\n' ' ')"
        finish failed
    elif [ -f "$here/skipped" ]; then
        note "skipped $1: $(cat "$here/skipped")"
    else
        note "ok $1"
    fi
}
"#;
