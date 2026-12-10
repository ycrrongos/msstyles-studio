# Drive the file explorer in headless Edge: expand C:\...\fixtures and open a
# theme through the tree (absolute paths), then screenshot.
param(
    [string]$Url = 'http://127.0.0.1:43130/',
    [int]$Port = 9227,
    [string]$Screenshot = ''
)

$ErrorActionPreference = 'Stop'
$edge = 'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe'
$profile = Join-Path $env:TEMP ("studio-explorer-" + [guid]::NewGuid().ToString('N'))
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

    $script = @'
(async () => {
  const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const rowByPath = (path) => [...document.querySelectorAll('.tree-row')].find((row) => row.dataset.path === path);
  const clickPath = async (path) => {
    const row = rowByPath(path);
    if (!row) return false;
    row.click();
    await sleep(900);
    return true;
  };
  const steps = [
    'C:\\',
    'C:\\NaOS',
    'C:\\NaOS\\msstyles-studio',
    'C:\\NaOS\\msstyles-studio\\fixtures',
    'C:\\NaOS\\msstyles-studio\\fixtures\\aero-26100.msstyles',
  ];
  const clicked = [];
  for (const step of steps) clicked.push([step, await clickPath(step)]);
  await sleep(2500);
  return JSON.stringify({
    clicked,
    rows: document.querySelectorAll('.tree-row').length,
    statusFile: document.getElementById('status-file').textContent,
    preset: document.getElementById('preset-select').value,
    metrics: document.getElementById('frame-metrics').textContent,
    activeRows: [...document.querySelectorAll('.tree-row.active')].map((row) => row.dataset.path),
  });
})()
'@
    $report.explorer = Eval $ws 1 $script

    if ($Screenshot) {
        $shot = Send-Cdp -Ws $ws -Id 2 -Method 'Page.captureScreenshot' -Params @{ format = 'png' }
        [IO.File]::WriteAllBytes($Screenshot, [Convert]::FromBase64String($shot.result.data))
    }
    $ws.Dispose()
    $report | ConvertTo-Json -Compress
} finally {
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $profile -ErrorAction SilentlyContinue
}
