//! Every shell runs inside a Windows Job Object.
//!
//! On Windows, Ctrl+C can end a wrapper (`pnpm.cmd`, `npm.cmd`…) while the real
//! child (`node`) keeps running attached to the console: PowerShell is back at
//! its prompt but output keeps arriving. Orphans keep a dead parent PID, so a
//! parent/child walk misses them; job membership does not. Closing a pane ends
//! the console processes it started.
//!
//! Only console programs are ended: GUI apps started from the shell (`code .`,
//! `notepad`, `start chrome`) also land in the job but live on their own, so no
//! KILL_ON_JOB_CLOSE (it took VS Code down with the pane).
//! ponytail: a GUI app a dev server starts (an Electron dev window) outlives the pane.

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER, HANDLE};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCPROW_OWNER_PID,
    TCP_TABLE_OWNER_PID_LISTENER,
};
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOBOBJECT_BASIC_PROCESS_ID_LIST,
    JobObjectBasicProcessIdList, QueryInformationJobObject,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
    PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess,
};

pub struct Job(HANDLE);

impl Job {
    /// Put `pid` (the shell) in a new job. Children it spawns join automatically.
    pub fn for_process(pid: u32) -> Option<Self> {
        // SAFETY: plain Win32 calls; every handle is checked and closed (Drop for the job).
        unsafe {
            let job = Job(CreateJobObjectW(std::ptr::null(), std::ptr::null()));
            if job.0.is_null() {
                return None;
            }
            let proc = OpenProcess(PROCESS_SET_QUOTA | PROCESS_TERMINATE, 0, pid);
            if proc.is_null() {
                return None;
            }
            let ok = AssignProcessToJobObject(job.0, proc) != 0;
            CloseHandle(proc);
            ok.then_some(job)
        }
    }

    /// PIDs currently in the job.
    fn pids(&self) -> Vec<u32> {
        const MAX: usize = 4096;
        // Header (two u32) + ULONG_PTR array; usize-aligned buffer.
        let mut buf = vec![0usize; 2 + MAX];
        // SAFETY: buffer is large and aligned enough for the variable-length struct.
        unsafe {
            let ok = QueryInformationJobObject(
                self.0,
                JobObjectBasicProcessIdList,
                buf.as_mut_ptr() as *mut _,
                (buf.len() * std::mem::size_of::<usize>()) as u32,
                std::ptr::null_mut(),
            );
            if ok == 0 {
                return vec![];
            }
            let list = &*(buf.as_ptr() as *const JOBOBJECT_BASIC_PROCESS_ID_LIST);
            let n = (list.NumberOfProcessIdsInList as usize).min(MAX);
            std::slice::from_raw_parts(list.ProcessIdList.as_ptr(), n)
                .iter()
                .map(|&p| p as u32)
                .collect()
        }
    }

    /// Terminate the job's console processes except `keep` (the shell). Returns how many.
    pub fn kill_except(&self, keep: u32) -> usize {
        self.pids()
            .into_iter()
            .filter(|&pid| pid != keep && !is_console_host(pid))
            .filter(|&pid| !exe_path(pid).is_some_and(|p| is_gui_exe(&p)))
            .filter(|&pid| terminate(pid))
            .count()
    }
}

pub fn terminate(pid: u32) -> bool {
    // SAFETY: handle opened for termination only and always closed.
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if h.is_null() {
            return false;
        }
        let ok = TerminateProcess(h, 1) != 0;
        CloseHandle(h);
        ok
    }
}

/// A TCP port in LISTEN state owned by a process of this desktop session.
pub struct Port {
    pub port: u16,
    pub pid: u32,
    pub name: String,
}

/// Listening TCP ports (IPv4 and IPv6) of the user's own processes, by port.
/// Session 0 (services, System) is left out: those are not the dev servers
/// you want to see, and you could not end them anyway.
pub fn listening_ports() -> Vec<Port> {
    let session = |pid: u32| {
        let mut s = u32::MAX;
        // SAFETY: out-pointer to a local u32.
        (unsafe { ProcessIdToSessionId(pid, &mut s) } != 0).then_some(s)
    };
    let Some(mine) = session(std::process::id()) else {
        return vec![];
    };
    let mut found: Vec<(u16, u32)> = tcp_listeners(AF_INET)
        .into_iter()
        .chain(tcp_listeners(AF_INET6))
        .filter(|&(_, pid)| session(pid) == Some(mine))
        .collect();
    found.sort_unstable();
    found.dedup(); // same server on 0.0.0.0 and [::]
    found
        .into_iter()
        .map(|(port, pid)| Port {
            port,
            pid,
            name: exe_name(pid).unwrap_or_else(|| format!("PID {pid}")),
        })
        .collect()
}

/// (port, pid) of every listening socket of one address family.
fn tcp_listeners(af: u16) -> Vec<(u16, u32)> {
    let mut size = 0u32;
    let mut buf: Vec<u32> = vec![];
    // The table can grow between the size query and the read: retry a few times.
    for _ in 0..4 {
        // SAFETY: `size` is the byte length of `buf` (u32-aligned, as the rows are).
        let rc = unsafe {
            GetExtendedTcpTable(
                buf.as_mut_ptr() as *mut _,
                &mut size,
                0,
                af as u32,
                TCP_TABLE_OWNER_PID_LISTENER,
                0,
            )
        };
        if rc == 0 {
            break;
        }
        if rc != ERROR_INSUFFICIENT_BUFFER {
            return vec![];
        }
        buf = vec![0; size as usize / 4 + 1];
    }
    if buf.is_empty() {
        return vec![];
    }
    let port = |p: u32| u16::from_be(p as u16); // network byte order, low 16 bits
    // SAFETY: on success `buf` holds dwNumEntries rows of the family's row type
    // right after the u32 count; the count is clamped to what fits in the buffer.
    unsafe {
        let n = buf[0] as usize;
        let rows = buf.as_ptr().add(1);
        let bytes = (buf.len() - 1) * 4;
        if af == AF_INET {
            let n = n.min(bytes / size_of::<MIB_TCPROW_OWNER_PID>());
            std::slice::from_raw_parts(rows as *const MIB_TCPROW_OWNER_PID, n)
                .iter()
                .map(|r| (port(r.dwLocalPort), r.dwOwningPid))
                .collect()
        } else {
            let n = n.min(bytes / size_of::<MIB_TCP6ROW_OWNER_PID>());
            std::slice::from_raw_parts(rows as *const MIB_TCP6ROW_OWNER_PID, n)
                .iter()
                .map(|r| (port(r.dwLocalPort), r.dwOwningPid))
                .collect()
        }
    }
}

/// conhost / OpenConsole own a console; killing them would crash its clients.
fn is_console_host(pid: u32) -> bool {
    exe_name(pid).is_some_and(|n| {
        n.eq_ignore_ascii_case("conhost.exe") || n.eq_ignore_ascii_case("OpenConsole.exe")
    })
}

fn exe_name(pid: u32) -> Option<String> {
    exe_path(pid).map(|p| p.rsplit('\\').next().unwrap_or_default().to_string())
}

/// PE header says Windows GUI subsystem (VS Code, notepad…), not console.
/// Unreadable or odd files count as console, so they still get cleaned up.
fn is_gui_exe(path: &str) -> bool {
    use std::io::Read;
    let mut head = [0u8; 1024];
    let Ok(n) = std::fs::File::open(path).and_then(|mut f| f.read(&mut head)) else {
        return false;
    };
    let head = &head[..n];
    let Some(pe) = head.get(0x3c..0x40).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
    else {
        return false;
    };
    // "PE\0\0", 20-byte COFF header, then Subsystem at +68 in the optional header.
    if head.get(pe..pe + 4) != Some(b"PE\0\0".as_slice()) {
        return false;
    }
    const IMAGE_SUBSYSTEM_WINDOWS_GUI: u16 = 2;
    head.get(pe + 24 + 68..pe + 24 + 70)
        .is_some_and(|b| u16::from_le_bytes([b[0], b[1]]) == IMAGE_SUBSYSTEM_WINDOWS_GUI)
}

fn exe_path(pid: u32) -> Option<String> {
    // SAFETY: query-only handle, closed before returning; buffer length is passed in.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) != 0;
        CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&buf[..len as usize]))
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        // Pane closing: end its console processes (shell included), spare GUI apps.
        self.kill_except(0);
        // SAFETY: we own the handle.
        unsafe { CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gui_exes_are_told_apart() {
        let win = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        assert!(is_gui_exe(&format!(r"{win}\explorer.exe")));
        assert!(!is_gui_exe(&format!(r"{win}\System32\cmd.exe")));
        assert!(!is_gui_exe(&format!(r"{win}\no-such.exe")));
    }

    #[test]
    fn lists_own_listening_port() {
        let v4 = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let v6 = std::net::TcpListener::bind("[::1]:0").ok();
        let ports = listening_ports();
        let me = std::process::id();
        for l in std::iter::once(&v4).chain(v6.as_ref()) {
            let p = l.local_addr().unwrap().port();
            assert!(ports.iter().any(|x| x.port == p && x.pid == me), "port {p} listed");
        }
        assert!(ports.windows(2).all(|w| (w[0].port, w[0].pid) < (w[1].port, w[1].pid)));
    }

    #[test]
    fn job_tracks_orphans_and_kills_them() {
        // Children inherit the job: the ping started by cmd is listed and killable
        // without walking parent PIDs (which break once a parent dies).
        let mut shell = std::process::Command::new("cmd")
            .args(["/c", "ping -n 30 127.0.0.1 >nul"])
            .spawn()
            .unwrap();
        let job = Job::for_process(shell.id()).expect("job");
        let ping = || {
            job.pids()
                .into_iter()
                .any(|p| exe_name(p).is_some_and(|n| n.eq_ignore_ascii_case("ping.exe")))
        };
        let start = std::time::Instant::now();
        while !ping() && start.elapsed().as_secs() < 5 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(job.pids().contains(&shell.id()));
        assert!(ping(), "child ping should be in the job");
        assert!(job.kill_except(shell.id()) >= 1);
        // With its child gone cmd exits normally (its console was not touched).
        assert!(shell.wait().unwrap().code().is_some());
        assert!(!ping());
    }

    #[test]
    fn job_finds_orphan_whose_parent_died() {
        // pnpm.cmd case: the wrapper exits, node keeps running with a dead parent.
        if std::process::Command::new("node")
            .arg("-v")
            .output()
            .is_err()
        {
            return; // node not installed
        }
        let mut shell = std::process::Command::new("cmd")
            .args([
                "/c",
                "start /b node -e \"process.on('SIGINT',()=>{});setInterval(()=>{},1000)\"",
            ])
            .spawn()
            .unwrap();
        let job = Job::for_process(shell.id()).expect("job");
        shell.wait().unwrap(); // the wrapper is gone…
        let node = || {
            job.pids()
                .into_iter()
                .any(|p| exe_name(p).is_some_and(|n| n.eq_ignore_ascii_case("node.exe")))
        };
        let start = std::time::Instant::now();
        while !node() && start.elapsed().as_secs() < 5 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(node(), "…but its orphaned node child is still in the job");
        job.kill_except(shell.id());
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(!node(), "orphan terminated");
    }
}
