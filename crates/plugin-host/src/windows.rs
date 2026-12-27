use std::{
    fs::File,
    io::{self, PipeReader, PipeWriter},
    mem::{size_of, size_of_val},
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{HANDLE_FLAG_INHERIT, LocalFree, SetHandleInformation},
    Security::{
        Authorization::*, DACL_SECURITY_INFORMATION, FreeSid, GetTokenInformation, Isolation::*,
        PSID, SECURITY_CAPABILITIES, TOKEN_GROUPS, TOKEN_QUERY, TokenCapabilities,
        TokenIsAppContainer,
    },
    Storage::FileSystem::{FILE_GENERIC_EXECUTE, FILE_GENERIC_READ},
    System::{JobObjects::*, Threading::*},
};

fn ok(result: i32) -> io::Result<()> {
    if result == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn status(code: u32) -> io::Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code as i32))
    }
}

struct Profile(Vec<u16>);
impl Drop for Profile {
    fn drop(&mut self) {
        unsafe {
            DeleteAppContainerProfile(self.0.as_ptr());
        }
    }
}
struct Sid(PSID);
impl Drop for Sid {
    fn drop(&mut self) {
        unsafe {
            FreeSid(self.0);
        }
    }
}

// Grant only this fresh container access to the disposable executable.
fn grant(path: &[u16], sid: PSID) -> io::Result<()> {
    unsafe {
        let mut descriptor = null_mut();
        let mut old = null_mut();
        status(GetNamedSecurityInfoW(
            path.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            &mut old,
            null_mut(),
            &mut descriptor,
        ))?;
        let mut entry = EXPLICIT_ACCESS_W {
            grfAccessPermissions: FILE_GENERIC_EXECUTE | FILE_GENERIC_READ,
            grfAccessMode: GRANT_ACCESS,
            ..Default::default()
        };
        BuildTrusteeWithSidW(&mut entry.Trustee, sid);
        let mut acl = null_mut();
        let code = SetEntriesInAclW(1, &entry, old, &mut acl);
        LocalFree(descriptor);
        status(code)?;
        let code = SetNamedSecurityInfoW(
            path.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            acl,
            null(),
        );
        LocalFree(acl.cast());
        status(code)
    }
}

struct Attributes(Vec<usize>);
impl Drop for Attributes {
    fn drop(&mut self) {
        unsafe {
            DeleteProcThreadAttributeList(self.0.as_mut_ptr().cast());
        }
    }
}

pub struct Process {
    job: OwnedHandle,
    child: OwnedHandle,
    _profile: Profile,
}
impl Drop for Process {
    fn drop(&mut self) {
        unsafe {
            TerminateJobObject(self.job.as_raw_handle(), 1);
            WaitForSingleObject(self.child.as_raw_handle(), 2000);
        }
    }
}

pub fn spawn(exe: &Path, input: PipeReader, output: PipeWriter) -> io::Result<Process> {
    let dir = exe.parent().unwrap();
    let path: Vec<_> = exe.as_os_str().encode_wide().chain([0]).collect();
    let cwd: Vec<_> = dir.as_os_str().encode_wide().chain([0]).collect();
    let name: Vec<_> = format!(
        "YarixAmp.Plugin.{}\0",
        dir.file_name()
            .unwrap()
            .to_string_lossy()
            .trim_start_matches('.')
    )
    .encode_utf16()
    .collect();
    let stderr = File::options().write(true).open("NUL")?;
    let handles = [
        input.as_raw_handle(),
        output.as_raw_handle(),
        stderr.as_raw_handle(),
    ];
    let mut env: Vec<u16> = "SystemRoot=".encode_utf16().collect();
    env.extend(
        std::env::var_os("SystemRoot")
            .ok_or_else(|| super::invalid("Missing SystemRoot"))?
            .encode_wide(),
    );
    env.extend([0, 0]);
    unsafe {
        let mut sid = null_mut();
        let hr = CreateAppContainerProfile(
            name.as_ptr(),
            name.as_ptr(),
            name.as_ptr(),
            null(),
            0,
            &mut sid,
        );
        if hr < 0 {
            return Err(io::Error::from_raw_os_error(hr));
        }
        let profile = Profile(name);
        let sid = Sid(sid);
        grant(&cwd, sid.0)?;
        grant(&path, sid.0)?;
        let caps = SECURITY_CAPABILITIES {
            AppContainerSid: sid.0,
            ..Default::default()
        };
        let raw = CreateJobObjectW(null(), null());
        if raw.is_null() {
            return Err(io::Error::last_os_error());
        }
        let job = OwnedHandle::from_raw_handle(raw);
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags =
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
        limits.BasicLimitInformation.ActiveProcessLimit = 1;
        ok(SetInformationJobObject(
            raw,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        ))?;
        for handle in handles {
            ok(SetHandleInformation(
                handle,
                HANDLE_FLAG_INHERIT,
                HANDLE_FLAG_INHERIT,
            ))?;
        }
        let mut bytes = 0;
        InitializeProcThreadAttributeList(null_mut(), 3, 0, &mut bytes);
        if bytes == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut storage = vec![0usize; bytes.div_ceil(size_of::<usize>())];
        let list = storage.as_mut_ptr().cast();
        ok(InitializeProcThreadAttributeList(list, 3, 0, &mut bytes))?;
        let _attributes = Attributes(storage);
        // The container, exact handle list and single-process job apply before any tool code.
        for (key, value, size) in [
            (
                PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,
                (&raw const caps).cast(),
                size_of_val(&caps),
            ),
            (
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
                handles.as_ptr().cast(),
                size_of_val(&handles),
            ),
            (
                PROC_THREAD_ATTRIBUTE_JOB_LIST,
                (&raw const raw).cast(),
                size_of_val(&raw),
            ),
        ] {
            ok(UpdateProcThreadAttribute(
                list,
                0,
                key as usize,
                value,
                size,
                null_mut(),
                null(),
            ))?;
        }
        let startup = STARTUPINFOEXW {
            StartupInfo: STARTUPINFOW {
                cb: size_of::<STARTUPINFOEXW>() as u32,
                dwFlags: STARTF_USESTDHANDLES,
                hStdInput: handles[0],
                hStdOutput: handles[1],
                hStdError: handles[2],
                ..Default::default()
            },
            lpAttributeList: list,
        };
        let mut child = PROCESS_INFORMATION::default();
        let mut cmd: Vec<u16> = "plugin.exe\0".encode_utf16().collect();
        ok(CreateProcessW(
            path.as_ptr(),
            cmd.as_mut_ptr(),
            null(),
            null(),
            1,
            EXTENDED_STARTUPINFO_PRESENT
                | CREATE_NO_WINDOW
                | CREATE_UNICODE_ENVIRONMENT
                | CREATE_SUSPENDED,
            env.as_ptr().cast(),
            cwd.as_ptr(),
            &startup.StartupInfo,
            &mut child,
        ))?;
        let thread = OwnedHandle::from_raw_handle(child.hThread);
        let process = Process {
            job,
            child: OwnedHandle::from_raw_handle(child.hProcess),
            _profile: profile,
        };
        // Fail closed before the first instruction, including on systems with restricted jobs.
        let mut in_job = 0;
        ok(IsProcessInJob(child.hProcess, raw, &mut in_job))?;
        let mut token = null_mut();
        ok(OpenProcessToken(child.hProcess, TOKEN_QUERY, &mut token))?;
        let token = OwnedHandle::from_raw_handle(token);
        let mut container = 0u32;
        let mut groups = TOKEN_GROUPS::default();
        let mut len = 0;
        ok(GetTokenInformation(
            token.as_raw_handle(),
            TokenIsAppContainer,
            (&raw mut container).cast(),
            size_of_val(&container) as u32,
            &mut len,
        ))?;
        ok(GetTokenInformation(
            token.as_raw_handle(),
            TokenCapabilities,
            (&raw mut groups).cast(),
            size_of_val(&groups) as u32,
            &mut len,
        ))?;
        if in_job == 0 || container == 0 || groups.GroupCount != 0 {
            return Err(super::invalid(
                "Missing offline AppContainer or job isolation",
            ));
        }
        if ResumeThread(thread.as_raw_handle()) != 1 {
            return Err(io::Error::last_os_error());
        }
        Ok(process)
    }
}
