//! Keep the short CLI name without linking a second copy of the compiler.
use std::{
    env, io,
    process::{Command, ExitCode},
};

fn main() -> io::Result<ExitCode> {
    let binary =
        env::current_exe()?.with_file_name(format!("javawc-cli{}", env::consts::EXE_SUFFIX));
    let mut command = Command::new(&binary);
    command.args(env::args_os().skip(1));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(command.exec())
    }
    #[cfg(not(unix))]
    {
        std::process::exit(command.status()?.code().unwrap_or(1))
    }
}
