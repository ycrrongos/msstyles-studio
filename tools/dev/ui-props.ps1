# Edit a property through the UI and save it, then verify it landed in the file.
param(
    [string]$Url = 'http://127.0.0.1:43130/',
    [int]$Port = 9228,
    [string]$Screenshot = ''
)

$ErrorActionPreference = 'Stop'
$edge = 'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe'
$root = Resolve-Path "$PSScriptRoot\..\.."
$source = Join-Path $root 'fixtures\aero-26100.msstyles'
$target = Join-Path $root 'fixtures\prop-ui.msstyles'
Copy-Item $source $target -Force
$targetPath = $target

$base = $Url.TrimEnd('/' )
$profile = Join-Path $env:TEMP ("studio-props-" + [guid]::NewGuid().ToString('N'))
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

    $jsPath = $targetPath.Replace('\', '\\')
    Eval $ws 1 "openStyle('$jsPath'); 'opening'" | Out-Null
    Start-Sleep -Milliseconds 2000

    $preview = Invoke-RestMethod -Uri "$base/api/preview" -TimeoutSec 30
    $btn = $preview.preview.regions | Where-Object { $_.widget -eq 'btn_standard' } | Select-Object -First 1
    if (-not $btn) { throw "btn_standard region missing" }
    $cx = [int]($btn.x + $btn.w / 2)
    $cy = [int]($btn.y + $btn.h / 2)
    $rect = Eval $ws 2 "JSON.stringify((()=>{const r=document.getElementById('canvas').getBoundingClientRect();return {l:r.left,t:r.top,w:r.width}})())" | ConvertFrom-Json
    $scale = $rect.w / 980.0
    $px = [int]($rect.l + $cx * $scale)
    $py = [int]($rect.t + $cy * $scale)

    Send-Cdp -Ws $ws -Id 3 -Method 'Input.dispatchMouseEvent' -Params @{ type = 'mouseMoved'; x = $px; y = $py; button = 'none' } | Out-Null
    Send-Cdp -Ws $ws -Id 4 -Method 'Input.dispatchMouseEvent' -Params @{ type = 'mousePressed'; x = $px; y = $py; button = 'left'; clickCount = 1 } | Out-Null
    Send-Cdp -Ws $ws -Id 5 -Method 'Input.dispatchMouseEvent' -Params @{ type = 'mouseReleased'; x = $px; y = $py; button = 'left'; clickCount = 1 } | Out-Null
    Start-Sleep -Milliseconds 900
    Send-Cdp -Ws $ws -Id 6 -Method 'Input.dispatchKeyEvent' -Params @{ type = 'keyDown'; key = 'e'; code = 'KeyE'; windowsVirtualKeyCode = 69; nativeVirtualKeyCode = 69 } | Out-Null
    Send-Cdp -Ws $ws -Id 7 -Method 'Input.dispatchKeyEvent' -Params @{ type = 'keyUp'; key = 'e'; code = 'KeyE'; windowsVirtualKeyCode = 69; nativeVirtualKeyCode = 69 } | Out-Null
    Start-Sleep -Milliseconds 1200

    $report.before = Eval $ws 8 @'
JSON.stringify({
  title: document.getElementById('sel-title').textContent,
  props: document.querySelectorAll('.prop').length,
  colors: document.querySelectorAll('.prop input[type=color]').length,
  dirty: document.getElementById('props-dirty').textContent,
})
'@

    $report.edit = Eval $ws 9 @'
(async () => {
  const rows = [...document.querySelectorAll('.prop')];
  const row = rows.find((item) => (item.querySelector('.name') || {}).textContent === 'TEXTCOLOR');
  if (!row) return JSON.stringify({error: 'TEXTCOLOR row missing'});
  const color = row.querySelector('input[type=color]');
  if (!color) return JSON.stringify({error: 'color input missing'});
  color.value = '#ff0000';
  color.dispatchEvent(new Event('input', { bubbles: true }));
  await new Promise((resolve) => setTimeout(resolve, 200));
  const dirty = document.getElementById('props-dirty').textContent;
  document.getElementById('props-save').click();
  await new Promise((resolve) => setTimeout(resolve, 1800));
  return JSON.stringify({
    dirty,
    after: document.getElementById('props-dirty').textContent,
    toast: document.getElementById('hint').textContent,
  });
})()
'@

    $check = Invoke-RestMethod -Uri "$base/api/props?class=Button&part=1&stateId=1" -TimeoutSec 30
    $report.saved = ($check.properties | Where-Object name -eq 'TEXTCOLOR' | Select-Object -First 1).value
    $report.backup = Test-Path "$targetPath.bak"

    if ($Screenshot) {
        $shot = Send-Cdp -Ws $ws -Id 11 -Method 'Page.captureScreenshot' -Params @{ format = 'png' }
        [IO.File]::WriteAllBytes($Screenshot, [Convert]::FromBase64String($shot.result.data))
    }
    $ws.Dispose()
    $report | ConvertTo-Json -Compress
} finally {
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $profile -ErrorAction SilentlyContinue
}
