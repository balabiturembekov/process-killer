use crate::{fmt_access_denied, fmt_not_found, fmt_pid_reused_skipped, fmt_terminate_success};
use sysinfo::{Pid, Process, Signal};

#[derive(Debug, PartialEq)]
pub enum ProcessResult {
    Success { name: String, pid: Pid },
    AccessDenied { name: String, pid: Pid },
    PidReusedSkipped(Pid),
    NotFound(Pid),
}

pub trait ActionCommand {
    fn execute(&self, process: &Process) -> ProcessResult;
}

pub struct TerminateCommand;

impl ActionCommand for TerminateCommand {
    fn execute(&self, process: &Process) -> ProcessResult {
        let name = process.name().to_string_lossy().to_string();
        let pid = process.pid();

        if process.kill_with(Signal::Term).unwrap_or(false) {
            ProcessResult::Success { name, pid }
        } else {
            ProcessResult::AccessDenied { name, pid }
        }
    }
}

pub struct StatusReporter;

impl StatusReporter {
    pub fn format(result: ProcessResult) -> String {
        match result {
            ProcessResult::Success { name, pid } => {
                format!(fmt_terminate_success!(), name, pid)
            }
            ProcessResult::AccessDenied { name, pid } => {
                format!(fmt_access_denied!(), name, pid)
            }
            ProcessResult::PidReusedSkipped(pid) => {
                format!(fmt_pid_reused_skipped!(), pid)
            }
            ProcessResult::NotFound(pid) => {
                format!(fmt_not_found!(), pid)
            }
        }
    }
}
