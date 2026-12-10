# Headless UI probe: drive the preview UI in Edge headless over CDP, click a
# point in canvas coordinates and report what the inspector selected.
#
# Usage: powershell -NoProfile -ExecutionPolicy Bypass -File tools\dev\ui-probe.ps1 [-X 150] [-Y 228] [-Url http://127.0.0.1:43130/]
param(
    [int]$X = 150,
    [int]$Y = 228,
    [string]$Url = 'http://127.0.0.1:43130/',
    [int]$Port = 9223,
    [string]$Screenshot = '',
    [string]$Scene = ''
)

$ErrorActionPreference = 'Stop'
$edge = 'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe'
if (-not (Test-Path $edge)) { throw "Edge not found: $edge" }

try {
    Invoke-WebRequest -Uri ($Url.TrimEnd('/') + '/api/samples') -TimeoutSec 5 | Out-Null
} catch {
    throw "preview server not reachable at $Url (start it with: studio serve --port 43130)"
}

$profile = Join-Path $env:TEMP ("studio-ui-probe-" + [guid]::NewGuid().ToString('N'))
$edgeProc = Start-Process -FilePath $edge -PassThru -ArgumentList @(
    '--headless=new', '--disable-gpu', '--hide-scrollbars', '--window-size=1400,900',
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

$result = $null
try {
    $page = $null
    for ($i = 0; $i -lt 20 -and -not $page; $i++) {
        Start-Sleep -Milliseconds 300
        try {
            $targets = Invoke-RestMethod -Uri "http://127.0.0.1:$Port/json" -TimeoutSec 3
            $page = $targets | Where-Object { $_.type -eq 'page' } | Select-Object -First 1
        } catch { }
    }
    if (-not $page) { throw "could not find the headless page" }

    $ws = New-Object System.Net.WebSockets.ClientWebSocket
    $ws.ConnectAsync([Uri]$page.webSocketDebuggerUrl, [Threading.CancellationToken]::None).Wait(5000) | Out-Null

    # Give the page time to load the first sample and the preview bitmap.
    Start-Sleep -Milliseconds 1500

    $expression = @"
new Promise((resolve) => {
  const img = document.getElementById('canvas');
  if (!img || !img.src) { resolve(JSON.stringify({ error: 'no preview loaded' })); return; }
  const clickAt = () => {
    const r = img.getBoundingClientRect();
    const ev = new MouseEvent('click', { bubbles: true, clientX: r.left + $X, clientY: r.top + $Y });
    document.getElementById('stage').dispatchEvent(ev);
    setTimeout(() => resolve(JSON.stringify({
      title: document.getElementById('sel-title').textContent,
      sub: document.getElementById('sel-sub').textContent,
      props: document.querySelectorAll('.prop').length,
      firstProp: (document.querySelector('.prop .name') || {}).textContent || '',
      scene: (document.querySelector('.scene-tab.active') || {}).textContent || ''
    })), 900);
  };
  const wanted = '$Scene';
  if (wanted) {
    const tab = document.querySelector('.scene-tab[data-scene="' + wanted + '"]');
    if (tab) { tab.click(); setTimeout(clickAt, 1200); return; }
  }
  clickAt();
})
"@

    $response = Send-Cdp -Ws $ws -Id 1 -Method 'Runtime.evaluate' -Params @{
        expression = $expression
        awaitPromise = $true
        returnByValue = $true
    }
    $result = $response.result.result.value

    if ($Screenshot) {
        $shot = Send-Cdp -Ws $ws -Id 2 -Method 'Page.captureScreenshot' -Params @{ format = 'png' }
        if ($shot.result.data) {
            $dir = Split-Path -Parent $Screenshot
            if ($dir) { New-Item -ItemType Directory -Force $dir | Out-Null }
            [IO.File]::WriteAllBytes($Screenshot, [Convert]::FromBase64String($shot.result.data))
        }
    }

    $ws.Dispose()
} finally {
    Stop-Process -Id $edgeProc.Id -Force -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $profile -ErrorAction SilentlyContinue
}

if (-not $result) { throw 'no result from the page' }
Write-Output $result
