#[macro_use]
mod commands;
mod controller;
mod locales;
mod strategies;

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use commands::{StatusReporter, TerminateCommand};
use controller::ProcessController;
use strategies::SubstringMatch;

fn main() {
    let mut sys = System::new();

    let search_strategy = SubstringMatch::new("ncalayer");
    let action_command = TerminateCommand;

    let initial_refresh_kind = ProcessRefreshKind::nothing()
        .with_exe(UpdateKind::Always)
        .with_cmd(UpdateKind::Always)
        .without_tasks();

    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, initial_refresh_kind);

    let mut controller = ProcessController::new(&mut sys);
    let results = controller.execute_action(&search_strategy, &action_command);

    if results.is_empty() {
        println!("{}", msg_processes_not_found!());
        return;
    }

    for result in results {
        println!("{}", StatusReporter::format(result));
    }
}
