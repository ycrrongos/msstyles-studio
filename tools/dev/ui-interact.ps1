# Drive the interactive preview UI in headless Edge over CDP with real input
# events: click a checkbox (Windows toggle), press E, preview one state, switch tab.
#
# Usage: powershell -NoProfile -ExecutionPolicy Bypass -File tools\dev\ui-interact.ps1 [-Screenshot work\ui.png]
param(
    [string]$Url = 'http://127.0.0.1:43130/',
    [int]$Port = 9224,
    [string]$Screenshot = '',
    [string]$File = ''
)

$ErrorActionPreference = 'Stop'
$edge = 'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe'
if (-not (Test-Path $edge)) { throw "Edge not found: $edge" }

$base = $Url.TrimEnd('/')
if ([string]::IsNullOrEmpty($File)) {
    $candidate = Join-Path (Resolve-Path "$PSScriptRoot\..\..") 'fixtures\aero-26100.msstyles'
    if (Test-Path $candidate) { $File = $candidate }
}
if ($File) {
    Invoke-RestMethod -Uri ($base + '/api/open?path=' + [uri]::EscapeDataString($File)) -TimeoutSec 30 | Out-Null
}
$preview = Invoke-RestMethod -Uri "$base/api/preview" -TimeoutSec 20
if (-not $preview.preview) { throw "no preview; open a style first" }

function Center($region) {
    return @{ x = [int]($region.x + $region.w / 2); y = [int]($region.y + $region.h / 2) }
}
$check = $preview.preview.regions | Where-Object { $_.widget -eq 'chk_unchecked' } | Select-Object -First 1
$tab2 = $preview.preview.regions | Where-Object { $_.widget -eq 'tabs_2' } | Select-Object -First 1
if (-not $check -or -not $tab2) { throw "expected widget regions not found" }
$cp = Center $check
$tp = Center $tab2

$profile = Join-Path $env:TEMP ("studio-ui-interact-" + [guid]::NewGuid().ToString('N'))
$edgeProc = Start-Process -FilePath $edge -PassThru -ArgumentList @(
    '--headless=new', '--disable-gpu', '--hide-scrollbars', '--window-size=1400,950',
    "--remote-debugging-port=$Port", "--user-data-dir=$profile", $Url
)

function Send-Cdp {
    param($Ws, [int]$Id, [string]$Method, [hashtable]$Params)
    $payload = @{ id = $Id; method = $Method; params = $Params } | ConvertTo-Json -Depth 8 -Compress
    $bytes = [Text.Encoding]::UTF8.GetBytes($payload)
    $ws.SendAsync([ArraySegment[byte]]::new($bytes), 'Text', $true, [Threading.CancellationToken]::None).Wait(5000) | Out-Null
    while ($true) {
        $builder = New-Object System.Text.StringBuilder
        while ($true) {
            $buffer = New-Object byte[] 65536
            $receive = $ws.ReceiveAsync([ArraySegment[byte]]::new($buffer), [Threading.CancellationToken]::None)
            if (-not $receive.Wait(15000)) { throw "CDP receive timed out" }
            [void]$builder.Append([Text.Encoding]::UTF8.GetString($buffer, 0, $receive.Result.Count))
            if ($receive.Result.EndOfMessage) { break }
        }
        $obj = $builder.ToString() | ConvertFrom-Json
        if ($obj.id -eq $Id) { return $obj }
    }
}

function Eval($Ws, [int]$Id, [string]$Expression) {
    $response = Send-Cdp -Ws $Ws -Id $Id -Method 'Runtime.evaluate' -Params @{
        expression = $Expression
        awaitPromise = $true
        returnByValue = $true
    }
    return $response.result.result.value
}

function Mouse($Ws, [int]$Id, [string]$Type, [int]$X, [int]$Y, [string]$Button = 'left', [int]$Clicks = 1) {
    $params = @{ type = $Type; x = $X; y = $Y; button = $Button; clickCount = $Clicks }
    Send-Cdp -Ws $Ws -Id $Id -Method 'Input.dispatchMouseEvent' -Params $params | Out-Null
}

function Key($Ws, [int]$Id, [string]$Key) {
    $code = if ($Key -eq 'Escape') { 'Escape' } else { 'KeyE' }
    $vk = if ($Key -eq 'Escape') { 27 } else { 69 }
    Send-Cdp -Ws $Ws -Id $Id -Method 'Input.dispatchKeyEvent' -Params @{
        type = 'keyDown'; key = $Key; code = $code; windowsVirtualKeyCode = $vk; nativeVirtualKeyCode = $vk
    } | Out-Null
    Send-Cdp -Ws $Ws -Id ($Id + 1) -Method 'Input.dispatchKeyEvent' -Params @{
        type = 'keyUp'; key = $Key; code = $code; windowsVirtualKeyCode = $vk; nativeVirtualKeyCode = $vk
    } | Out-Null
}

$report = [ordered]@{}
try {
    $page = $null
    for ($i = 0; $i -lt 25 -and -not $page; $i++) {
        Start-Sleep -Milliseconds 300
        try {
            $targets = Invoke-RestMethod -Uri "http://127.0.0.1:$Port/json" -TimeoutSec 3
            $page = $targets | Where-Object { $_.type -eq 'page' } | Select-Object -First 1
        } catch { }
    }
    if (-not $page) { throw "could not find the headless page" }
    $ws = New-Object System.Net.WebSockets.ClientWebSocket
    $ws.ConnectAsync([Uri]$page.webSocketDebuggerUrl, [Threading.CancellationToken]::None).Wait(5000) | Out-Null
    Start-Sleep -Milliseconds 4000

    $rectJson = Eval $ws 10 "JSON.stringify((() => { const r = document.getElementById('canvas').getBoundingClientRect(); return { l: r.left, t: r.top, w: r.width }; })())"
    $rect = $rectJson | ConvertFrom-Json
    if (-not $rect) { throw "canvas not ready" }
    $scale = $rect.w / 980.0
    $px = [int]($rect.l + $cp.x * $scale)
    $py = [int]($rect.t + $cp.y * $scale)
    $tx = [int]($rect.l + $tp.x * $scale)
    $ty = [int]($rect.t + $tp.y * $scale)

    Mouse $ws 11 'mouseMoved' $px $py
    Start-Sleep -Milliseconds 600
    $report.after_move = Eval $ws 12 "JSON.stringify({hover: document.getElementById('status-hover').textContent})"

    Mouse $ws 13 'mousePressed' $px $py
    Start-Sleep -Milliseconds 300
    Mouse $ws 14 'mouseReleased' $px $py
    Start-Sleep -Milliseconds 900
    $report.after_click = Eval $ws 15 "JSON.stringify({title: document.getElementById('sel-title').textContent, sub: document.getElementById('sel-sub').textContent})"

    Key $ws 16 'e'
    Start-Sleep -Milliseconds 900
    $report.inspect = Eval $ws 18 @"
JSON.stringify({
  title: document.getElementById('sel-title').textContent,
  sub: document.getElementById('sel-sub').textContent,
  chips: document.querySelectorAll('#states .chip').length,
  current: (document.querySelector('#states .chip.current') || {}).textContent || '',
  props: document.querySelectorAll('.prop').length
})
"@

    Eval $ws 19 "(() => { const chips = [...document.querySelectorAll('#states .chip')]; const t = chips.find(c => c.textContent === 'UNCHECKEDDISABLED') || chips[3]; if (t) t.click(); return 'ok'; })()" | Out-Null
    Start-Sleep -Milliseconds 1000
    $report.after_state = Eval $ws 20 "JSON.stringify({sub: document.getElementById('sel-sub').textContent, current: (document.querySelector('#states .chip.current') || {}).textContent || ''})"

    Key $ws 21 'Escape'
    Start-Sleep -Milliseconds 700
    Mouse $ws 23 'mousePressed' $tx $ty
    Start-Sleep -Milliseconds 250
    Mouse $ws 24 'mouseReleased' $tx $ty
    Start-Sleep -Milliseconds 900
    $report.after_tab = Eval $ws 25 "JSON.stringify({sub: document.getElementById('sel-sub').textContent})"

    if ($Screenshot) {
        $shot = Send-Cdp -Ws $ws -Id 26 -Method 'Page.captureScreenshot' -Params @{ format = 'png' }
        if ($shot.result.data) {
            $dir = Split-Path -Parent $Screenshot
            if ($dir) { New-Item -ItemType Directory -Force $dir | Out-Null }
            [IO.File]::WriteAllBytes($Screenshot, [Convert]::FromBase64String($shot.result.data))
        }
    }
    $ws.Dispose()
    $report | ConvertTo-Json -Compress
} finally {
    Stop-Process -Id $edgeProc.Id -Force -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $profile -ErrorAction SilentlyContinue
}
