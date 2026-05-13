use crate::commands::{ActionCommand, ProcessResult};
use crate::strategies::MatchStrategy;
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

pub struct ProcessController<'a> {
    sys: &'a mut System,
    self_pid: Option<Pid>,
}

#[derive(Clone, Copy)]
struct ProcessSnapshot {
    pid: Pid,
    start_time: u64,
}

impl<'a> ProcessController<'a> {
    pub fn new(sys: &'a mut System) -> Self {
        Self {
            sys,
            self_pid: sysinfo::get_current_pid().ok(),
        }
    }

    pub fn execute_action(
        &mut self,
        matcher: &dyn MatchStrategy,
        command: &dyn ActionCommand,
    ) -> Vec<ProcessResult> {
        let target_processes: Vec<ProcessSnapshot> = self
            .sys
            .processes()
            .iter()
            .filter(|&(&pid, _)| Some(pid) != self.self_pid)
            .filter(|(_, process)| matcher.is_match(process))
            .map(|(&pid, process)| ProcessSnapshot {
                pid,
                start_time: process.start_time(),
            })
            .collect();

        self.execute_action_for_snapshots(target_processes, command)
    }

    fn execute_action_for_snapshots(
        &mut self,
        target_processes: Vec<ProcessSnapshot>,
        command: &dyn ActionCommand,
    ) -> Vec<ProcessResult> {
        let mut results = Vec::new();

        let refresh_kind = ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::Always)
            .with_cmd(UpdateKind::Always)
            .without_tasks();

        for snapshot in target_processes {
            self.sys.refresh_processes_specifics(
                ProcessesToUpdate::Some(&[snapshot.pid]),
                true,
                refresh_kind,
            );

            let res = match self.sys.process(snapshot.pid) {
                Some(current_process) => {
                    if current_process.start_time() == snapshot.start_time {
                        command.execute(current_process)
                    } else {
                        ProcessResult::PidReusedSkipped(snapshot.pid)
                    }
                }
                None => ProcessResult::NotFound(snapshot.pid),
            };

            results.push(res);
        }

        results
    }
}

#[cfg(test)]
mod tests {
    use super::{ProcessController, ProcessSnapshot};
    use crate::commands::{ActionCommand, ProcessResult};
    use crate::strategies::MatchStrategy;
    use std::process::{Child, Command};
    use std::thread;
    use std::time::{Duration, Instant};
    use sysinfo::{Pid, Process, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

    struct ExactPidMatch(Pid);

    impl MatchStrategy for ExactPidMatch {
        fn is_match(&self, process: &Process) -> bool {
            process.pid() == self.0
        }
    }

    struct MatchEverything;

    impl MatchStrategy for MatchEverything {
        fn is_match(&self, _process: &Process) -> bool {
            true
        }
    }

    struct SuccessCommand;

    impl ActionCommand for SuccessCommand {
        fn execute(&self, process: &Process) -> ProcessResult {
            ProcessResult::Success {
                name: process.name().to_string_lossy().into_owned(),
                pid: process.pid(),
            }
        }
    }

    struct PanicCommand;

    impl ActionCommand for PanicCommand {
        fn execute(&self, process: &Process) -> ProcessResult {
            panic!(
                "self process should not be passed to command: {}",
                process.pid()
            );
        }
    }

    fn process_refresh_kind() -> ProcessRefreshKind {
        ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::Always)
            .with_cmd(UpdateKind::Always)
            .without_tasks()
    }

    fn refresh_process(sys: &mut System, pid: Pid) -> Option<u64> {
        sys.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[pid]),
            true,
            process_refresh_kind(),
        );
        sys.process(pid).map(Process::start_time)
    }

    #[cfg(unix)]
    fn spawn_sleep() -> Child {
        Command::new("sleep")
            .arg("5")
            .spawn()
            .expect("sleep helper process should spawn")
    }

    #[cfg(unix)]
    fn wait_until_visible(sys: &mut System, pid: Pid) -> u64 {
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if let Some(start_time) = refresh_process(sys, pid) {
                return start_time;
            }
            thread::sleep(Duration::from_millis(20));
        }
        panic!("child process {pid} should become visible in sysinfo");
    }

    #[cfg(unix)]
    fn terminate_child(child: &mut Child) {
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    #[cfg(unix)]
    fn execute_action_succeeds_when_process_identity_is_continuous() {
        let mut child = spawn_sleep();
        let pid = Pid::from_u32(child.id());
        let mut sys = System::new();
        wait_until_visible(&mut sys, pid);

        let mut controller = ProcessController::new(&mut sys);
        let results = controller.execute_action(&ExactPidMatch(pid), &SuccessCommand);

        terminate_child(&mut child);

        assert_eq!(results.len(), 1);
        assert!(matches!(
            &results[0],
            ProcessResult::Success { pid: result_pid, .. } if *result_pid == pid
        ));
    }

    #[test]
    #[cfg(unix)]
    fn execute_action_skips_stale_snapshot_when_pid_identity_changes() {
        let mut child = spawn_sleep();
        let pid = Pid::from_u32(child.id());
        let mut sys = System::new();
        let observed_start_time = wait_until_visible(&mut sys, pid);
        let stale_start_time = observed_start_time.saturating_add(1);

        let mut controller = ProcessController::new(&mut sys);
        let results = controller.execute_action_for_snapshots(
            vec![ProcessSnapshot {
                pid,
                start_time: stale_start_time,
            }],
            &SuccessCommand,
        );

        terminate_child(&mut child);

        assert_eq!(results, vec![ProcessResult::PidReusedSkipped(pid)]);
    }

    #[test]
    fn execute_action_excludes_current_process_even_when_matcher_matches_everything() {
        let current_pid = sysinfo::get_current_pid().expect("current pid should be available");
        let mut sys = System::new();
        refresh_process(&mut sys, current_pid)
            .expect("current process should be visible in sysinfo");

        let mut controller = ProcessController::new(&mut sys);
        let results = controller.execute_action(&MatchEverything, &PanicCommand);

        assert!(results.is_empty());
    }
}
