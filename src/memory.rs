//! Track descendants rather than matching all msedgewebview2.exe processes on the desktop.
use std::{collections::HashSet, mem::size_of};
use windows::Win32::{
    Foundation::{CloseHandle, HANDLE},
    System::{
        Diagnostics::ToolHelp::*,
        ProcessStatus::*,
        Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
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

fn descendants(root: u32, edges: &[(u32, u32)]) -> HashSet<u32> {
    let mut pids = HashSet::from([root]);
    loop {
        let before = pids.len();
        for &(parent, child) in edges {
            if pids.contains(&parent) {
                pids.insert(child);
            }
        }
        if before == pids.len() {
            return pids;
        }
    }
}

fn tree() -> Option<HashSet<u32>> {
    unsafe {
        let snapshot = Owned(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?);
        let mut e = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut edges = Vec::new();
        Process32FirstW(snapshot.0, &mut e).ok()?;
        loop {
            edges.push((e.th32ParentProcessID, e.th32ProcessID));
            if Process32NextW(snapshot.0, &mut e).is_err() {
                break;
            }
        }
        Some(descendants(std::process::id(), &edges))
    }
}

fn measure() -> Option<(usize, bool)> {
    let (mut resident, mut commit, mut modern) = (0, 0, true);
    for id in tree()? {
        unsafe {
            let handle = Owned(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?);
            let mut info = PROCESS_MEMORY_COUNTERS_EX2::default();
            let ptr = std::ptr::from_mut(&mut info).cast();
            let size = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
            if GetProcessMemoryInfo(handle.0, ptr, size).is_err() {
                GetProcessMemoryInfo(
                    handle.0,
                    ptr,
                    size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
                )
                .ok()?;
                modern = false;
            }
            modern &= info.cb >= size;
            resident += info.PrivateWorkingSetSize;
            commit += info.PrivateUsage;
        }
    }
    Some(if modern && resident > 0 {
        (resident, true)
    } else {
        (commit, false)
    })
}

pub fn label() -> String {
    match measure() {
        Some((bytes, resident)) => format!(
            "{:.0} MiB {}",
            bytes as f64 / 1048576.0,
            if resident { "RAM" } else { "commit" }
        ),
        None => "RAM unavailable".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn includes_host_and_deep_children_only_once() {
        assert_eq!(
            descendants(
                10,
                &[(30, 40), (90, 21), (20, 30), (10, 20), (20, 30), (4, 10)]
            ),
            HashSet::from([10, 20, 30, 40])
        );
    }

    #[test]
    fn current_tree_reports_memory() {
        let (bytes, _) = measure().expect("accessible process tree");
        assert!(bytes > 0);
    }
}
