//! Track descendants by process ID and creation time. Keep the verified handles
//! open until the measurement finishes so a recycled PID cannot replace them.
use crate::{budget::Physical, metrics::Process};
use std::{collections::HashMap, mem::size_of};
use windows::Win32::{
    Foundation::{CloseHandle, ERROR_NO_MORE_FILES, FILETIME, HANDLE},
    System::{
        Diagnostics::ToolHelp::*,
        ProcessStatus::*,
        SystemInformation::{GetSystemTimePreciseAsFileTime, GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    },
};

struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn descendants<T>(
    root: u32,
    edges: &[(u32, u32)],
    snapshot_time: u64,
    mut inspect: impl FnMut(u32) -> Option<(u64, T)>,
) -> Option<HashMap<u32, (u64, T)>> {
    let mut pids = HashMap::from([(root, inspect(root)?)]);
    loop {
        let before = pids.len();
        for &(parent, child) in edges {
            if pids.contains_key(&child) {
                continue;
            }
            let Some((start, _)) = pids.get(&parent) else {
                continue;
            };
            let entry = inspect(child)?;
            // Its PID might have changed hands since the snapshot was taken.
            if entry.0 > snapshot_time {
                return None;
            }
            if entry.0 >= *start {
                pids.insert(child, entry);
            }
        }
        if before == pids.len() {
            return Some(pids);
        }
    }
}

fn ticks(t: FILETIME) -> u64 {
    (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
}

struct Inspected {
    handle: Owned,
    ticks: u64,
}

fn inspect(id: u32) -> Option<(u64, Inspected)> {
    unsafe {
        let handle = Owned(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?);
        let mut created = FILETIME::default();
        let mut exit = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        GetProcessTimes(handle.0, &mut created, &mut exit, &mut kernel, &mut user).ok()?;
        Some((
            ticks(created),
            Inspected {
                handle,
                ticks: ticks(kernel).checked_add(ticks(user))?,
            },
        ))
    }
}

pub fn still_current(sample: &Process) -> bool {
    inspect(sample.pid).is_some_and(|(created, _)| created == sample.created)
}

fn tree() -> Option<HashMap<u32, (u64, Inspected)>> {
    unsafe {
        let snapshot_time = ticks(GetSystemTimePreciseAsFileTime());
        let snapshot = Owned(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?);
        let mut e = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut edges = Vec::new();
        Process32FirstW(snapshot.0, &mut e).ok()?;
        loop {
            edges.push((e.th32ParentProcessID, e.th32ProcessID));
            if let Err(error) = Process32NextW(snapshot.0, &mut e) {
                if error.code() != ERROR_NO_MORE_FILES.to_hresult() {
                    return None;
                }
                break;
            }
        }
        descendants(std::process::id(), &edges, snapshot_time, inspect)
    }
}

pub struct Snapshot {
    pub at: std::time::Instant,
    pub working_set: usize,
    pub resident: Option<usize>,
    pub commit: usize,
    pub count: usize,
    pub processes: Vec<Process>,
}

pub fn measure(track_cpu: bool) -> Option<Snapshot> {
    let (mut resident, mut commit, mut modern) = (0_usize, 0_usize, true);
    let mut working_set = 0usize;
    let tree = tree()?;
    let at = std::time::Instant::now();
    let count = tree.len();
    let mut processes = Vec::new();
    for (pid, (created, process)) in tree {
        let handle = process.handle;
        unsafe {
            let mut info = PROCESS_MEMORY_COUNTERS_EX2::default();
            let ptr = std::ptr::from_mut(&mut info).cast();
            let size = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
            let extended = GetProcessMemoryInfo(handle.0, ptr, size).is_ok();
            if !extended {
                GetProcessMemoryInfo(
                    handle.0,
                    ptr,
                    size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
                )
                .ok()?;
            }
            working_set = working_set.checked_add(info.WorkingSetSize)?;
            let available = extended && info.cb >= size;
            modern &= available;
            if track_cpu {
                processes.push(Process {
                    pid,
                    created,
                    ticks: process.ticks,
                    resident: (available && info.PrivateWorkingSetSize > 0)
                        .then_some(info.PrivateWorkingSetSize),
                });
            }
            resident = resident.checked_add(info.PrivateWorkingSetSize)?;
            commit = commit.checked_add(info.PrivateUsage)?;
        }
    }
    processes.sort_unstable_by_key(|p| p.pid);
    Some(Snapshot {
        at,
        working_set,
        resident: (modern && resident > 0).then_some(resident),
        commit,
        count,
        processes,
    })
}

pub fn physical() -> Option<Physical> {
    let mut info = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe { GlobalMemoryStatusEx(&mut info) }.ok()?;
    Some(Physical {
        total: info.ullTotalPhys,
        available: info.ullAvailPhys,
    })
}

pub fn reading(sample: Option<&Snapshot>) -> (String, Option<usize>) {
    match sample {
        Some(s) => {
            let (bytes, kind) = s.resident.map_or((s.commit, "commit"), |n| (n, "RAM"));
            let label = format!("{:.0} MiB {kind}", bytes as f64 / 1048576.0);
            (label, s.resident)
        }
        None => ("RAM unavailable".to_string(), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn includes_host_and_deep_children_only_once() {
        let edges = [(30, 40), (90, 21), (20, 30), (10, 20), (20, 30), (4, 10)];
        let found = descendants(10, &edges, 1, |_| Some((1, ()))).unwrap();
        let ids: HashSet<_> = found.into_keys().collect();
        assert_eq!(ids, HashSet::from([10, 20, 30, 40]));
    }

    #[test]
    fn stale_parent_link_cannot_inflate_the_budget() {
        let edges = [(2, 5), (3, 4), (2, 3), (1, 2)];
        let started = [0, 10, 20, 15, 30, 20];
        let found = descendants(1, &edges, 30, |id| Some((started[id as usize], ()))).unwrap();
        let ids: HashSet<_> = found.into_keys().collect();
        assert_eq!(ids, HashSet::from([1, 2, 5]));
        assert!(descendants(1, &edges, 30, |id| (id == 1).then_some((10, ()))).is_none());
    }

    #[test]
    fn replaced_process_invalidates_the_reading() {
        let times = |id| Some((if id == 1 { 10 } else { 30 }, ()));
        assert!(descendants(1, &[(1, 2)], 20, times).is_none());
        assert!(descendants(1, &[(1, 2)], 30, times).is_some());
    }

    #[test]
    fn physical_memory_is_available_on_windows() {
        let ram = physical().expect("physical memory counters");
        assert!(ram.total > 0 && ram.total >= ram.available);
    }

    #[test]
    fn current_tree_reports_memory() {
        let sample = measure(true).expect("accessible process tree");
        assert!(sample.commit > 0);
        assert_eq!(sample.processes.len(), sample.count);
        assert!(sample.processes.iter().any(|p| p.pid == std::process::id()));
        assert!(measure(false).unwrap().processes.is_empty());
    }

    #[test]
    fn commit_fallback_never_drives_the_resident_budget() {
        let mut s = Snapshot {
            at: std::time::Instant::now(),
            working_set: 8 << 20,
            resident: None,
            commit: 4 << 20,
            count: 1,
            processes: vec![],
        };
        assert_eq!(reading(None), ("RAM unavailable".into(), None));
        assert_eq!(reading(Some(&s)), ("4 MiB commit".into(), None));
        s.resident = Some(2 << 20);
        assert_eq!(reading(Some(&s)), ("2 MiB RAM".into(), Some(2 << 20)));
    }
}
