use std::{
    io::{self, PipeReader, PipeWriter},
    path::Path,
    process::{Child, Command, Stdio},
};

pub struct Process(Child);

pub fn spawn(exe: &Path, input: PipeReader, output: PipeWriter) -> io::Result<Process> {
    // Require explicit namespaces. Never retry with weaker flags or execute the tool directly.
    let mut cmd = Command::new("/usr/bin/bwrap");
    cmd.env_clear().current_dir("/").args([
        "--unshare-all",
        "--unshare-user",
        "--unshare-net",
        "--disable-userns",
        "--new-session",
        "--die-with-parent",
        "--cap-drop",
        "ALL",
        "--dev",
        "/dev",
        "--proc",
        "/proc",
        "--tmpfs",
        "/tmp",
    ]);
    for dir in ["/usr/lib", "/usr/lib64", "/lib", "/lib64"] {
        cmd.args(["--ro-bind-try", dir, dir]);
    }
    cmd.arg("--ro-bind")
        .arg(exe)
        .args(["/plugin", "--chdir", "/tmp", "--", "/plugin"])
        .stdin(input)
        .stdout(output)
        .stderr(Stdio::null())
        .spawn()
        .map(Process)
        .map_err(|e| io::Error::new(e.kind(), format!("Cannot start /usr/bin/bwrap. {e}")))
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
