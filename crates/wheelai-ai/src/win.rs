//! Windows: a provider and everything it starts live in one Job Object that dies with WheelAI,
//! and an executable runs only with a valid Authenticode signature from its maker.
use super::{Check, Fault, Why};
use std::{
    ffi::c_void,
    os::windows::{ffi::OsStrExt, io::AsRawHandle, process::CommandExt},
    path::Path,
    process::{Child, Command},
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, HWND, INVALID_HANDLE_VALUE},
        Security::{
            Cryptography::{
                CERT_NAME_ATTR_TYPE, CERT_NAME_SIMPLE_DISPLAY_TYPE, CertGetNameStringW,
                szOID_ORGANIZATION_NAME,
            },
            WinTrust::{
                WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_FILE_INFO,
                WTD_CHOICE_FILE, WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT, WTD_REVOKE_WHOLECHAIN,
                WTD_STATEACTION_CLOSE, WTD_STATEACTION_VERIFY, WTD_UI_NONE,
                WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData, WinVerifyTrust,
            },
        },
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First,
                Thread32Next,
            },
            JobObjects::{
                AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
                JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
                JobObjectExtendedLimitInformation, SetInformationJobObject, TerminateJobObject,
            },
            Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegGetValueW},
            Threading::{
                CREATE_NO_WINDOW, CREATE_SUSPENDED, OpenThread, ResumeThread, THREAD_SUSPEND_RESUME,
            },
        },
    },
    core::{PCWSTR, w},
};

const LAUNCH: Fault = Why::Launch.say("Cannot launch the AI provider");

/// A kill-on-close Job Object holding one provider's process tree.
pub(crate) struct Job(HANDLE);
// SAFETY: a job handle may be used and closed from any thread.
unsafe impl Send for Job {}
impl Job {
    pub(crate) fn stop(&self) {
        // SAFETY: the handle is open until drop.
        let _ = unsafe { TerminateJobObject(self.0, 1) };
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: owned handle, closed once. Closing it ends anything still in the job.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Starts `command` with no console window, suspended, puts it in a new job and only then lets
/// it run, so nothing it starts can escape the job. Unless `children`, the job holds one process,
/// so the program can't start any other.
pub(crate) fn spawn(command: &mut Command, children: bool) -> Check<(Child, Job)> {
    // SAFETY: plain object creation; the handle is owned by `Job`.
    let job = Job(unsafe { CreateJobObjectW(None, PCWSTR::null()) }.map_err(|_| LAUNCH)?);
    let mut limit = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limit.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    if !children {
        limit.BasicLimitInformation.LimitFlags |= JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
        limit.BasicLimitInformation.ActiveProcessLimit = 1;
    }
    // SAFETY: `limit` is the structure the class names, with its own size.
    unsafe {
        SetInformationJobObject(
            job.0,
            JobObjectExtendedLimitInformation,
            &limit as *const _ as *const c_void,
            size_of_val(&limit) as u32,
        )
    }
    .map_err(|_| LAUNCH)?;
    let mut child = command
        .creation_flags((CREATE_NO_WINDOW | CREATE_SUSPENDED).0)
        .spawn()
        .map_err(|_| LAUNCH)?;
    // SAFETY: the child's process handle stays open while `child` lives.
    let joined = unsafe { AssignProcessToJobObject(job.0, HANDLE(child.as_raw_handle())) }.is_ok();
    if !joined || !resume(child.id()) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(LAUNCH);
    }
    Ok((child, job))
}
/// Resumes the threads of a process created suspended. A new process has just its first one.
fn resume(pid: u32) -> bool {
    // SAFETY: a snapshot handle, closed below.
    let Ok(snap) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) }) else {
        return false;
    };
    let mut entry = THREADENTRY32 {
        dwSize: size_of::<THREADENTRY32>() as u32,
        ..Default::default()
    };
    let mut resumed = 0;
    // SAFETY: `entry` is sized for the walk.
    let mut more = unsafe { Thread32First(snap, &mut entry) }.is_ok();
    while more {
        if entry.th32OwnerProcessID == pid {
            // SAFETY: the thread handle is closed straight after use.
            if let Ok(t) = unsafe { OpenThread(THREAD_SUSPEND_RESUME, false, entry.th32ThreadID) } {
                if unsafe { ResumeThread(t) } != u32::MAX {
                    resumed += 1
                }
                let _ = unsafe { CloseHandle(t) };
            }
        }
        // SAFETY: as above.
        more = unsafe { Thread32Next(snap, &mut entry) }.is_ok();
    }
    // SAFETY: owned snapshot handle.
    let _ = unsafe { CloseHandle(snap) };
    resumed > 0
}

/// What Authenticode says about an executable's signature.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Signer {
    /// No embedded signature.
    Unsigned,
    /// A signature that doesn't verify: tampered, expired, revoked or untrusted.
    Invalid,
    /// Revocation couldn't be checked, which needs the network.
    Offline,
    /// A valid signature, with its certificate's common name and organization.
    Signed { name: String, organization: String },
}

/// Whether `path` has a valid Authenticode signature, checked for revocation along the chain,
/// whose signing certificate names `publisher` as both its common name and its organization.
/// Fails when revocation can't be checked, which needs the network.
pub(crate) fn signed(path: &Path, publisher: &str) -> Check<bool> {
    match signer(path) {
        Signer::Offline => {
            Err(Why::Broken.say("Cannot check the AI's signature. Check your connection."))
        }
        Signer::Signed { name, organization } => Ok(name == publisher && organization == publisher),
        Signer::Unsigned | Signer::Invalid => Ok(false),
    }
}

/// Checks `path`'s embedded Authenticode signature, with revocation along the whole chain.
pub fn signer(path: &Path) -> Signer {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut file = WINTRUST_FILE_INFO {
        cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(wide.as_ptr()),
        ..Default::default()
    };
    let mut data = WINTRUST_DATA {
        cbStruct: size_of::<WINTRUST_DATA>() as u32,
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_WHOLECHAIN,
        dwUnionChoice: WTD_CHOICE_FILE,
        dwStateAction: WTD_STATEACTION_VERIFY,
        dwProvFlags: WTD_REVOCATION_CHECK_CHAIN_EXCLUDE_ROOT,
        ..Default::default()
    };
    data.Anonymous.pFile = &mut file;
    let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let no_ui = HWND(INVALID_HANDLE_VALUE.0);
    // SAFETY: `data` points at `file`, which points at `wide`; all outlive both calls.
    let status = unsafe { WinVerifyTrust(no_ui, &mut action, &mut data as *mut _ as *mut c_void) };
    let names = (status == 0).then(|| {
        // SAFETY: valid state data after a successful verify, read before it's closed.
        unsafe {
            let signer = WTHelperGetProvSignerFromChain(
                WTHelperProvDataFromStateData(data.hWVTStateData),
                0,
                false,
                0,
            );
            if signer.is_null() || (*signer).csCertChain == 0 || (*signer).pasCertChain.is_null() {
                return None;
            }
            let cert = (*(*signer).pasCertChain).pCert;
            if cert.is_null() {
                return None;
            }
            let name = |kind, param: Option<*const c_void>| {
                let mut buf = [0u16; 256];
                let n = CertGetNameStringW(cert, kind, 0, param, Some(&mut buf)) as usize;
                String::from_utf16_lossy(&buf[..n.saturating_sub(1).min(buf.len())])
            };
            Some((
                name(CERT_NAME_SIMPLE_DISPLAY_TYPE, None),
                name(
                    CERT_NAME_ATTR_TYPE,
                    Some(szOID_ORGANIZATION_NAME.0 as *const c_void),
                ),
            ))
        }
    });
    data.dwStateAction = WTD_STATEACTION_CLOSE;
    // SAFETY: releases the state data from the verify above.
    unsafe { WinVerifyTrust(no_ui, &mut action, &mut data as *mut _ as *mut c_void) };
    match (status as u32, names.flatten()) {
        (0, Some((name, organization))) => Signer::Signed { name, organization },
        // TRUST_E_NOSIGNATURE.
        (0x800B_0100, _) => Signer::Unsigned,
        // CRYPT_E_NO_REVOCATION_CHECK, CRYPT_E_REVOCATION_OFFLINE and CERT_E_REVOCATION_FAILURE.
        (0x8009_2012 | 0x8009_2013 | 0x800B_010E, _) => Signer::Offline,
        _ => Signer::Invalid,
    }
}

/// Whether this Windows has the MXC sandbox Codex runs in: Windows 11 24H2 or 25H2 from
/// update 9278, or anything newer.
pub(crate) fn mxc() -> bool {
    windows_build().is_some_and(|(build, ubr)| mxc_ready(build, ubr))
}
/// The Windows build and update revision, such as `(26100, 9278)`.
pub fn windows_build() -> Option<(u32, u32)> {
    let key = w!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let mut buf = [0u16; 16];
    let mut size = size_of_val(&buf) as u32;
    // SAFETY: the buffer and its size in bytes are passed together.
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key,
            w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut c_void),
            Some(&mut size),
        )
    };
    let build = String::from_utf16_lossy(&buf[..(size as usize / 2).min(buf.len())]);
    let build = build.trim_end_matches('\0').parse::<u32>().ok()?;
    if read.is_err() {
        return None;
    }
    let mut ubr = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: as above, for a DWORD.
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key,
            w!("UBR"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut ubr as *mut u32 as *mut c_void),
            Some(&mut size),
        )
    };
    if read.is_err() {
        return None;
    }
    Some((build, ubr))
}
fn mxc_ready(build: u32, ubr: u32) -> bool {
    match build {
        26100 | 26200 => ubr >= 9278,
        b => b > 26200,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mxc_builds() {
        assert!(!mxc_ready(22631, 9999));
        assert!(!mxc_ready(26100, 9277));
        assert!(mxc_ready(26100, 9278));
        assert!(mxc_ready(26200, 9300));
        assert!(!mxc_ready(26120, 9999));
        assert!(mxc_ready(26300, 0));
    }
    #[test]
    fn unsigned_and_wrong_publisher_refused() {
        let cmd = Path::new(r"C:\Windows\System32\cmd.exe");
        assert_eq!(signed(cmd, "OpenAI OpCo, LLC"), Ok(false));
        let exe = std::env::current_exe().unwrap();
        assert_eq!(signed(&exe, "GitHub, Inc."), Ok(false));
        assert_eq!(signer(&exe), Signer::Unsigned);
        assert!(windows_build().is_some_and(|(build, _)| build >= 22000));
    }
    #[test]
    fn job_runs_and_stops_a_tree() {
        let mut command = Command::new(r"C:\Windows\System32\cmd.exe");
        command.args(["/d", "/c", "ping -n 30 127.0.0.1 >nul"]);
        let (mut child, job) = spawn(&mut command, true).unwrap();
        assert!(matches!(child.try_wait(), Ok(None)));
        job.stop();
        assert!(child.wait().is_ok());
    }
    #[test]
    fn a_lone_job_cannot_start_programs() {
        let run = |children| {
            let mut command = Command::new(r"C:\Windows\System32\cmd.exe");
            command.args(["/d", "/c", r"C:\Windows\System32\whoami.exe >nul 2>nul"]);
            let (mut child, _job) = spawn(&mut command, children).unwrap();
            child.wait().unwrap().success()
        };
        assert!(run(true));
        assert!(!run(false));
    }
}
