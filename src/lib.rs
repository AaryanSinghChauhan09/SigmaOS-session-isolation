#![forbid(unsafe_code)]
//! SigmaOS-session-isolation — namespace isolation inventory.
//!
//! Reads /proc/<pid>/ns/* symlinks to determine which
//! namespaces a process lives in and whether it shares the
//! init namespace (host) or is isolated (container/flatpak).

/// Known namespace types.
pub const NS_TYPES: &[&str] = &[
    "cgroup",
    "ipc",
    "mnt",
    "net",
    "pid",
    "pid_for_children",
    "time",
    "time_for_children",
    "user",
    "uts",
];

/// Namespace identity of a process.
#[derive(Debug, Clone, Default)]
pub struct NsInfo {
    pub pid: u32,
    pub namespaces: Vec<(String, String)>, // (type, target e.g. "mnt:[4026531841]")
}

impl NsInfo {
    /// Namespace types present.
    pub fn types(&self) -> Vec<&str> {
        self.namespaces.iter().map(|(t, _)| t.as_str()).collect()
    }
    /// Whether a namespace type is shared with pid 1 (init) — i.e. NOT isolated.
    pub fn shared_with_init(&self, ns_type: &str, init: &NsInfo) -> bool {
        let mine = self
            .namespaces
            .iter()
            .find(|(t, _)| t == ns_type)
            .map(|(_, v)| v.as_str());
        let theirs = init
            .namespaces
            .iter()
            .find(|(t, _)| t == ns_type)
            .map(|(_, v)| v.as_str());
        mine.is_some() && mine == theirs
    }
    /// Count of namespaces differing from init.
    pub fn isolated_count(&self, init: &NsInfo) -> usize {
        self.namespaces
            .iter()
            .filter(|(t, v)| {
                init.namespaces
                    .iter()
                    .find(|(it, _)| it == t)
                    .map(|(_, iv)| iv)
                    != Some(v)
            })
            .count()
    }
}

/// Read namespaces for a pid.
pub fn inspect(pid: u32) -> Option<NsInfo> {
    let base = format!("/proc/{pid}/ns");
    let rd = std::fs::read_dir(&base).ok()?;
    let mut namespaces = Vec::new();
    for e in rd.flatten() {
        let t = e.file_name().to_string_lossy().to_string();
        if let Ok(target) = std::fs::read_link(e.path()) {
            namespaces.push((t, target.to_string_lossy().to_string()));
        }
    }
    namespaces.sort();
    Some(NsInfo { pid, namespaces })
}

/// Inspect self and init (init may be unreadable under hidepid/ptrace_scope).
/// Falls back to comparing against PID 1 when readable, else self.
pub fn self_and_init() -> (NsInfo, NsInfo) {
    let me = inspect(std::process::id()).unwrap_or_default();
    let init = inspect(1)
        .filter(|i| !i.namespaces.is_empty())
        .unwrap_or_else(|| me.clone());
    (me, init)
}

/// Isolation verdict for a pid (vs init).
pub fn verdict(pid: u32) -> String {
    let init = inspect(1).filter(|i| !i.namespaces.is_empty());
    let Some(me) = inspect(pid) else {
        return "cannot inspect".into();
    };
    let Some(init) = init else {
        return "init unreadable; cannot compare".into();
    };
    let n = me.isolated_count(&init);
    if n == 0 {
        "shares all namespaces with init (host context)".into()
    } else {
        format!("isolated in {n} namespace(s) from init")
    }
}

/// Processes with non-init namespaces (container scan).
pub fn isolated_processes() -> Vec<(u32, usize)> {
    let init = inspect(1).unwrap_or_default();
    if init.namespaces.is_empty() {
        return vec![];
    } // init unreadable
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir("/proc") {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.chars().all(|c| c.is_ascii_digit()) {
                if let Ok(p) = n.parse::<u32>() {
                    if let Some(info) = inspect(p) {
                        let iso = info.isolated_count(&init);
                        if iso > 0 {
                            out.push((p, iso));
                        }
                    }
                }
            }
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspect_self() {
        let me = inspect(std::process::id()).unwrap();
        assert!(!me.namespaces.is_empty());
        assert!(me.namespaces.iter().any(|(t, _)| t == "mnt"));
        assert!(me.namespaces.iter().any(|(t, _)| t == "pid"));
    }

    #[test]
    fn init_comparison() {
        let (me, init) = self_and_init();
        // init may be unreadable (hidepid) → falls back to self (0 isolated)
        assert!(me.namespaces.iter().any(|(t, _)| t == "mnt"));
        assert_eq!(me.isolated_count(&init), 0);
    }
}
