# Replay two switch sequences in the installed browser. The live policy stays unchanged.
function Invoke-RetentionCheck {
    $server = [TeaFixture]::new()
    $origin = "http://127.0.0.1:$($server.Port)"
    try {
        Invoke-TestWindow 'prediction' @('--mode=performance','--load-all',"$origin/page/1","$origin/page/2","$origin/page/3","$origin/page/4") {
            param($driver,$proc,$window)
            Wait-Title $proc 4
            Wait-Condition {([regex]::Matches($driver.Trace,'document ready')).Count -eq 4} 'four live tabs'
            $active = 4
            foreach ($scenario in @(
                @{Path=@(1,2,3,4,1); Score='lru 0 predicted 1'},
                @{Path=@(2,3,4,1,3); Score='lru 1 predicted 0'}
            )) {
                Select-MemoryOption $driver 'n'
                foreach ($id in $scenario.Path) {
                    [TeaFixture]::Tab($window,($id-1),4,$false,($active-1))
                    Wait-Title $proc $id
                    $active = $id
                }
                Wait-Condition {$driver.Trace.Contains("Mode Retention switches 5 $($scenario.Score)")} 'equal capacity comparison'
                if ($CaptureWindow -and $active -eq 1) {
                    [TeaFixture]::OpenOptions($window)
                    Wait-Condition {$driver.InMenu} 'comparison results'
                    Start-Sleep -Milliseconds 400
                    Save-Window $proc "$dir/TeaTab-retention.png"
                    $driver.MenuKey('n')
                    Wait-Condition {!$driver.InMenu} 'erase the first trial'
                } else { Select-MemoryOption $driver 'n' }
            }
            Wait-Condition {([regex]::Matches($driver.Trace,'comparison erased')).Count -eq 2} 'two independent trials'
            foreach ($id in 1..4) {
                if ($server.Visits("/page/$id") -ne 1) { throw 'Comparison caused a page request' }
            }
            if ($driver.Trace -match 'suspended|unloaded') {throw 'The comparison changed live retention'}
        }
    } finally { $server.Dispose() }
    Write-Host 'Retention trial verified a win and a loss with live tab switches'
}
