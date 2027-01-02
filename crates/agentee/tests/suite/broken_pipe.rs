use std::path::Path;

#[cfg(unix)]
use std::os::unix::process::ExitStatusExt;
#[cfg(unix)]
use std::process::{Child, Command, Stdio};

#[cfg(unix)]
fn close_stdout_and_wait(mut child: Child) -> (std::process::ExitStatus, Vec<u8>) {
    let mut stderr = child.stderr.take().unwrap();
    drop(child.stdout.take());
    let mut buf = Vec::new();
    use std::io::Read;
    let _ = stderr.read_to_end(&mut buf);
    let status = child.wait().unwrap();
    (status, buf)
}

#[cfg(unix)]
#[test]
fn printing_commands_die_quietly_on_a_closed_pipe() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lna");
    let cases: &[&[&str]] = &[
        &["stackups"],
        &["stackups", "--json"],
        &["docs"],
        &["list"],
        &["check"],
        &["show", "sim:lna-thermal"],
        &["models"],
    ];
    for args in cases {
        let child = Command::new(env!("CARGO_BIN_EXE_agentee"))
            .args(*args)
            .current_dir(&root)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|e| panic!("spawn {args:?}: {e}"));
        let (status, stderr) = close_stdout_and_wait(child);
        assert_ne!(
            status.code(),
            Some(101),
            "{args:?} panicked: {}",
            String::from_utf8_lossy(&stderr)
        );
        assert!(
            !String::from_utf8_lossy(&stderr).contains("panicked"),
            "{args:?} panicked: {}",
            String::from_utf8_lossy(&stderr)
        );
        assert!(
            status.success() || status.signal() == Some(13),
            "{args:?} exited unexpectedly: {status} stderr={}",
            String::from_utf8_lossy(&stderr)
        );
    }
}
