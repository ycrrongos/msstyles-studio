# Verify both window frames and the inspector help in headless Edge.
# Usage: powershell -NoProfile -ExecutionPolicy Bypass -File tools\dev\ui-frames.ps1 [-OutDir work]
param(
    [string]$Url = 'http://127.0.0.1:43130/',
    [int]$Port = 9226,
    [string]$OutDir = 'work'
)

$ErrorActionPreference = 'Stop'
$edge = 'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe'
if (-not (Test-Path $edge)) { throw "Edge not found" }

$base = $Url.TrimEnd('/')
$fixture = Join-Path (Resolve-Path "$PSScriptRoot\..\..") 'fixtures\aero-26100.msstyles'
Invoke-RestMethod -Uri ($base + '/api/open?path=' + [uri]::EscapeDataString($fixture)) -TimeoutSec 30 | Out-Null
$preview = Invoke-RestMethod -Uri "$base/api/preview" -TimeoutSec 30
$chk = $preview.preview.regions | Where-Object { $_.widget -eq 'chk_unchecked' } | Select-Object -First 1
if (-not $chk) { throw "checkbox region missing" }
$cx = [int]($chk.x + $chk.w / 2)
$cy = [int]($chk.y + $chk.h / 2)

New-Item -ItemType Directory -Force $OutDir | Out-Null
$outDirFull = (Resolve-Path $OutDir).Path
$profile = Join-Path $env:TEMP ("studio-frames-" + [guid]::NewGuid().ToString('N'))
$proc = Start-Process -FilePath $edge -PassThru -ArgumentList @(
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
    $r = Send-Cdp -Ws $Ws -Id $Id -Method 'Runtime.evaluate' -Params @{ expression = $Expression; awaitPromise = $true; returnByValue = $true }
    return $r.result.result.value
}

function Shot($Ws, [int]$Id, [string]$Path) {
    $shot = Send-Cdp -Ws $Ws -Id $Id -Method 'Page.captureScreenshot' -Params @{ format = 'png' }
    [IO.File]::WriteAllBytes($Path, [Convert]::FromBase64String($shot.result.data))
}

function Mouse($Ws, [int]$Id, [string]$Type, [int]$X, [int]$Y) {
    Send-Cdp -Ws $Ws -Id $Id -Method 'Input.dispatchMouseEvent' -Params @{ type = $Type; x = $X; y = $Y; button = 'left'; clickCount = 1 } | Out-Null
}

function Key($Ws, [int]$Id, [string]$Key) {
    $vk = if ($Key -eq 'Escape') { 27 } else { 69 }
    $code = if ($Key -eq 'Escape') { 'Escape' } else { 'KeyE' }
    Send-Cdp -Ws $Ws -Id $Id -Method 'Input.dispatchKeyEvent' -Params @{ type = 'keyDown'; key = $Key; code = $code; windowsVirtualKeyCode = $vk; nativeVirtualKeyCode = $vk } | Out-Null
    Send-Cdp -Ws $Ws -Id ($Id + 1) -Method 'Input.dispatchKeyEvent' -Params @{ type = 'keyUp'; key = $Key; code = $code; windowsVirtualKeyCode = $vk; nativeVirtualKeyCode = $vk } | Out-Null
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
    if (-not $page) { throw "no page" }
    $ws = New-Object System.Net.WebSockets.ClientWebSocket
    $ws.ConnectAsync([Uri]$page.webSocketDebuggerUrl, [Threading.CancellationToken]::None).Wait(5000) | Out-Null
    Start-Sleep -Milliseconds 4000

    # Window scene, modern frame.
    Eval $ws 1 "document.querySelector('.scene-tab[data-scene=window]').click(); 'ok'" | Out-Null
    Start-Sleep -Milliseconds 1200
    Eval $ws 2 "document.querySelector('.frame-tab[data-frame=modern]').click(); 'ok'" | Out-Null
    Start-Sleep -Milliseconds 1500
    Shot $ws 3 (Join-Path $outDirFull 'frame-modern-ui.png')

    # Basic frame.
    Eval $ws 4 "document.querySelector('.frame-tab[data-frame=basic]').click(); 'ok'" | Out-Null
    Start-Sleep -Milliseconds 1500
    Shot $ws 5 (Join-Path $outDirFull 'frame-basic-ui.png')
    $report.frames = Eval $ws 6 "JSON.stringify({active: [...document.querySelectorAll('.frame-tab.active')].map(t=>t.dataset.frame)})"

    # Controls scene + checkbox + E for property help.
    Eval $ws 7 "document.querySelector('.scene-tab[data-scene=controls]').click(); 'ok'" | Out-Null
    Start-Sleep -Milliseconds 1200
    $rect = Eval $ws 8 "JSON.stringify((()=>{const r=document.getElementById('canvas').getBoundingClientRect();return {l:r.left,t:r.top,w:r.width}})())" | ConvertFrom-Json
    $scale = $rect.w / 980.0
    $px = [int]($rect.l + $cx * $scale)
    $py = [int]($rect.t + $cy * $scale)
    Mouse $ws 9 'mouseMoved' $px $py
    Start-Sleep -Milliseconds 400
    Mouse $ws 10 'mousePressed' $px $py
    Start-Sleep -Milliseconds 250
    Mouse $ws 11 'mouseReleased' $px $py
    Start-Sleep -Milliseconds 900
    Key $ws 12 'e'
    Start-Sleep -Milliseconds 1200
    $report.help = Eval $ws 14 @"
JSON.stringify({
  title: document.getElementById('sel-title').textContent,
  classHelp: document.getElementById('sel-help').textContent,
  chips: document.querySelectorAll('#states .chip').length,
  props: document.querySelectorAll('.prop').length,
  helps: document.querySelectorAll('.prop .help').length,
  firstHelp: (document.querySelector('.prop .help') || {}).textContent || '',
  firstValue: (document.querySelector('.prop .value') || {}).textContent || '',
  body: document.body.innerText.slice(0, 60),
  layout: JSON.stringify(document.querySelector('.layout').getBoundingClientRect()),
  layoutDisplay: getComputedStyle(document.querySelector('.layout')).display,
  active: document.activeElement.tagName,
  menus: [...document.querySelectorAll('.enum-menu')].slice(0, 4).map((m) => m.className),
  bodyScroll: document.body.scrollHeight,
  viewport: innerWidth + 'x' + innerHeight
})
"@
    Shot $ws 15 (Join-Path $outDirFull 'inspector-help.png')
    $ws.Dispose()
    $report | ConvertTo-Json -Compress
} finally {
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $profile -ErrorAction SilentlyContinue
}
