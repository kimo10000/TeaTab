# ElapsedTime in Win32_PerfRawData_PerfProc_Process is the creation counter.
# A PID can outlive its parent and point at a later, unrelated process.
function Select-ProcessTree([uint32]$RootId, [object[]]$Snapshot) {
    $starts = [Collections.Generic.Dictionary[uint32,uint64]]::new()
    foreach ($p in $Snapshot) { $starts[$p.IDProcess] = $p.ElapsedTime }
    if (!$starts.ContainsKey($RootId)) { return }
    $ids = [Collections.Generic.HashSet[uint32]]::new()
    $null = $ids.Add($RootId)
    do {
        $before = $ids.Count
        foreach ($p in $Snapshot) {
            $parent = [uint32]$p.CreatingProcessID
            if ($ids.Contains($parent) -and [uint64]$p.ElapsedTime -ge $starts[$parent]) {
                $null = $ids.Add($p.IDProcess)
            }
        }
    } while ($before -ne $ids.Count)
    $Snapshot | Where-Object { $ids.Contains($_.IDProcess) }
}
