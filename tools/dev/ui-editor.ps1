# Open the image editor in headless Edge and capture a screenshot.
# Usage: powershell -NoProfile -ExecutionPolicy Bypass -File tools\dev\ui-editor.ps1 [-Screenshot work\editor.png]
param(
    [string]$Url = 'http://127.0.0.1:43131/',
    [int]$Port = 9225,
    [string]$Screenshot = ''
)

$ErrorActionPreference = 'Stop'
$edge = 'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe'
if (-not (Test-Path $edge)) { throw "Edge not found: $edge" }

$base = $Url.TrimEnd('/')
$fixture = Join-Path (Resolve-Path "$PSScriptRoot\..\..") 'fixtures\aero-26100.msstyles'
Invoke-RestMethod -Uri ($base + '/api/open?path=' + [uri]::EscapeDataString($fixture)) -TimeoutSec 30 | Out-Null

$profile = Join-Path $env:TEMP ("studio-editor-" + [guid]::NewGuid().ToString('N'))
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
    $response = Send-Cdp -Ws $Ws -Id $Id -Method 'Runtime.evaluate' -Params @{
        expression = $Expression; awaitPromise = $true; returnByValue = $true
    }
    return $response.result.result.value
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

    Eval $ws 1 "document.getElementById('open-editor').click(); 'opened'" | Out-Null
    Start-Sleep -Milliseconds 2500
    $report.opened = Eval $ws 2 @"
JSON.stringify({
  title: document.getElementById('editor-title').textContent,
  size: document.getElementById('editor-size').textContent,
  options: document.querySelectorAll('#editor-select option').length,
  visible: !document.getElementById('editor').classList.contains('hidden')
})
"@

    $report.margins = Eval $ws 3 @"
(() => {
  for (const [id, value] of [['m-left',4],['m-top',4],['m-right',4],['m-bottom',4]]) {
    const input = document.getElementById(id);
    input.value = value;
    input.dispatchEvent(new Event('change', { bubbles: true }));
  }
  return JSON.stringify({status: document.getElementById('editor-status').textContent});
})()
"@

    Eval $ws 4 "document.getElementById('adj-brightness').value = 110; document.getElementById('adj-brightness').dispatchEvent(new Event('input', { bubbles: true })); 'adj'" | Out-Null
    Start-Sleep -Milliseconds 800
    $report.preview = Eval $ws 5 "JSON.stringify({brightness: document.getElementById('adj-brightness-v').textContent})"

    if ($Screenshot) {
        $shot = Send-Cdp -Ws $ws -Id 6 -Method 'Page.captureScreenshot' -Params @{ format = 'png' }
        [IO.File]::WriteAllBytes($Screenshot, [Convert]::FromBase64String($shot.result.data))
    }
    $ws.Dispose()
    $report | ConvertTo-Json -Compress
} finally {
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $profile -ErrorAction SilentlyContinue
}
