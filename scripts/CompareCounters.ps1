# Pure interval arithmetic. Newly created, departed and reused PIDs make an
# interval incomplete. Never substitute zero for missing counters.
function Get-TreeCPU($Previous,$Current,[int]$Logical) {
    if (!$Previous.Count -or $Previous.Count -ne $Current.Count) {return}
    $old=@{}
    foreach ($p in $Previous) {$old["$($p.IDProcess)/$($p.ElapsedTime)"]=$p}
    $sum=0.0
    foreach ($p in $Current) {
        $before=$old["$($p.IDProcess)/$($p.ElapsedTime)"]
        if (!$before -or $null -eq $p.PercentProcessorTime -or $null -eq $before.PercentProcessorTime) {return}
        $ticks=[long]$p.Timestamp_Sys100NS-[long]$before.Timestamp_Sys100NS
        $work=[long]$p.PercentProcessorTime-[long]$before.PercentProcessorTime
        if ($ticks -le 0 -or $work -lt 0) {return}
        $sum+=100.0*$work/$ticks/$Logical
    }
    return [Math]::Round($sum,4)
}

function Get-PeakEngine($Tree,$Engines) {
    $loads=@{}
    foreach ($g in $Engines) {
        if ($g.Name -notmatch '^pid_(\d+)_(.+)$' -or [uint32]$Matches[1] -notin $Tree.IDProcess) {continue}
        if ($null -eq $g.UtilizationPercentage) {return}
        $loads[$Matches[2]]+=[double]$g.UtilizationPercentage
    }
    if ($loads.Count) {return ($loads.Values | Measure-Object -Maximum).Maximum}
}

function Get-ComparisonTree([int]$RootId) {
    $all = @(Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess,CreatingProcessID,ElapsedTime,Name,WorkingSetPrivate,PrivateBytes,PercentProcessorTime,Timestamp_Sys100NS)
    Select-ProcessTree $RootId $all
}

function Get-ObservedMean($Rows,[string]$Field) {
    $available=@($Rows | Where-Object {$null -ne $_.$Field})
    if ($available.Count) {return [Math]::Round(($available | Measure-Object $Field -Average).Average,3)}
}

function Add-ComparisonSamples([string]$Phase) {
    $previous=@()
    $samples=[Collections.Generic.List[object]]::new()
    for ($n=0; $n -le $Intervals; $n++) {
        if ($n) {Start-Sleep -Milliseconds 1100}
        $tree=@(Get-ComparisonTree $rootProcess.Id)
        if ($proc.HasExited -or $rootProcess.HasExited -or !$tree.Count -or $proc.Id -notin $tree.IDProcess) {
            throw "Lost $browser process tree"
        }
        if ($pages -gt 0 -and $tree.Count -lt 2) {throw 'Missing renderer descendants'}
        if ($browser -eq 'TeaTab' -and $pages -gt 0 -and !($tree.Name -match '^msedgewebview2')) {
            throw 'Missing WebView2 processes'
        }
        $ws=0L
        $commit=0L
        foreach ($p in $tree) {
            if ($null -eq $p.WorkingSetPrivate -or $null -eq $p.PrivateBytes) {throw 'Missing memory counter'}
            $tracked[$p.IDProcess]=$p.ElapsedTime
            $ws+=[long]$p.WorkingSetPrivate
            $commit+=[long]$p.PrivateBytes
            $raw.Add([pscustomobject]@{
                Trial=$trial; Phase=$Phase; Sample=$n; ProcessId=$p.IDProcess; Parent=$p.CreatingProcessID
                StartCounter=$p.ElapsedTime; Name=$p.Name; PrivateWSBytes=$p.WorkingSetPrivate
                CommitBytes=$p.PrivateBytes; Cpu100ns=$p.PercentProcessorTime; Time100ns=$p.Timestamp_Sys100NS
            })
        }
        $cpu=Get-TreeCPU $previous $tree $logical
        $previous=$tree
        if (!$n) {continue}
        $gpu=$null
        if ($hasGPU) {
            try {
                $engines=@(Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine -Property Name,UtilizationPercentage -ErrorAction Stop)
                $gpu=Get-PeakEngine $tree $engines
            } catch { $gpu=$null }
        }
        $row=[pscustomobject]@{
            Trial=$trial; Phase=$Phase; Sample=$n; Processes=$tree.Count
            PrivateMiB=$ws/1MB; CommitMiB=$commit/1MB; CPUPercent=$cpu; PeakEnginePercent=$gpu
        }
        $samples.Add($row)
        $intervalRows.Add($row)
    }
    return $samples
}

function Test-ComparisonCounters {
    function New-Reading([int]$Id,[int]$Birth,[int]$Time,[int]$Cpu) {
        [pscustomobject]@{IDProcess=$Id; ElapsedTime=$Birth; Timestamp_Sys100NS=$Time; PercentProcessorTime=$Cpu}
    }
    $one=@((New-Reading 4 1 100 0),(New-Reading 5 2 100 40))
    $two=@((New-Reading 4 1 200 10),(New-Reading 5 2 200 60))
    if ((Get-TreeCPU $one $two 2) -ne 15) {throw 'Whole-tree CPU interval mismatch'}
    $two[1].ElapsedTime=3
    if ($null -ne (Get-TreeCPU $one $two 2) -or $null -ne (Get-TreeCPU $one @($two[0]) 2)) {
        throw 'Reused or departed PID miscounted'
    }
    $gpu=@([pscustomobject]@{Name='pid_4_luid_1_eng_0';UtilizationPercentage=30},
        [pscustomobject]@{Name='pid_5_luid_1_eng_0';UtilizationPercentage=20},
        [pscustomobject]@{Name='pid_6_luid_1_eng_1';UtilizationPercentage=95})
    if ((Get-PeakEngine $one $gpu) -ne 50 -or $null -ne (Get-PeakEngine $one @())) {
        throw 'Unexpected GPU attribution'
    }
    $values=@([pscustomobject]@{Metric=0},[pscustomobject]@{Metric=$null},[pscustomobject]@{Metric=6})
    if ((Get-ObservedMean $values Metric) -ne 3 -or $null -ne (Get-ObservedMean @($values[1]) Metric)) {
        throw 'Unavailable counters must never become zero'
    }
}
