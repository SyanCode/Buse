# Installs Buse, then measures its start, its memory and its processor use.
# Made for the continuous integration: it clicks through the first launch, on the simulated printer.
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms, UIAutomationClient, UIAutomationTypes

$root = Split-Path $PSScriptRoot
$results = Join-Path $root "target/measures"
New-Item -ItemType Directory -Force $results | Out-Null

$setup = Get-Item "$root/target/release/bundle/nsis/*-setup.exe"
Start-Process $setup -ArgumentList "/S" -Wait
$folder = Join-Path $env:LOCALAPPDATA "Buse"
foreach ($file in "buse.exe", "buse-mcp.exe", "buse-browser.exe", "extension/manifest.json", "THIRD_PARTY_NOTICES.md") {
    if (-not (Test-Path "$folder/$file")) { throw "The installer forgot $file" }
}

function Get-Screen {
    $size = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = [System.Drawing.Bitmap]::new($size.Width, $size.Height)
    $graphics = [System.Drawing.Graphics]::FromImage($picture)
    $graphics.CopyFromScreen(0, 0, 0, 0, $picture.Size)
    $graphics.Dispose()
    $picture
}

function Get-Window($process) {
    $same = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::ProcessIdProperty, $process.Id)
    [System.Windows.Automation.AutomationElement]::RootElement.FindFirst("Children", $same)
}

# The page is drawn once its button exists for the system.
function Wait-Button($process, [string] $name, [int] $seconds = 30) {
    $wanted = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::NameProperty, $name)
    $limit = (Get-Date).AddSeconds($seconds)
    while ((Get-Date) -lt $limit) {
        $window = Get-Window $process
        $button = $window ? $window.FindFirst("Descendants", $wanted) : $null
        if ($button) { return $button }
        Start-Sleep -Milliseconds 10
    }
    (Get-Screen).Save("$results/stuck.png")
    throw "No button named $name"
}

function Invoke-Button($process, [string] $name) {
    (Wait-Button $process $name).GetCurrentPattern(
        [System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    Start-Sleep -Milliseconds 800
}

function Get-Family([int] $id) {
    $all = Get-CimInstance Win32_Process
    $family = @($id)
    for ($i = 0; $i -lt $family.Count; $i++) {
        $family += @($all | Where-Object ParentProcessId -EQ $family[$i] | ForEach-Object { [int] $_.ProcessId })
    }
    $family
}

function Measure-Rest($process, [string] $when) {
    Start-Sleep -Seconds 5
    $family = Get-Family $process.Id
    $before = (Get-Process -Id $family | Measure-Object CPU -Sum).Sum
    Start-Sleep -Seconds 20
    $used = (Get-Process -Id $family | Measure-Object CPU -Sum).Sum - $before
    $memory = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process |
        Where-Object { $family -contains $_.IDProcess }
    $total = ($memory | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB
    $own = ($memory | Where-Object IDProcess -EQ $process.Id).WorkingSetPrivate / 1MB
    $cpu = 100 * $used / 20 / [Environment]::ProcessorCount
    "{0}: {1:N0} MB, of which buse.exe {2:N0} MB; processor {3:N2} %" -f $when, $total, $own, $cpu
}

$lines = @()
$starts = foreach ($round in 1..5) {
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $buse = Start-Process "$folder/buse.exe" -PassThru
    Wait-Button $buse "I understand" | Out-Null
    $clock.ElapsedMilliseconds
    if ($round -lt 5) {
        Stop-Process $buse
        Start-Sleep -Seconds 2
    }
}
$lines += "start, from launch to a usable button: $($starts -join ', ') ms"
$lines += Measure-Rest $buse "first screen"

Invoke-Button $buse "I understand"
Invoke-Button $buse "Try with a simulated printer"
Invoke-Button $buse "Next"
Invoke-Button $buse "Later"
Invoke-Button $buse "Later"
$lines += Measure-Rest $buse "plate in 3D, simulated printer connected"
(Get-Screen).Save("$results/prepare.png")
Stop-Process $buse

$lines | Tee-Object "$results/measures.txt"
