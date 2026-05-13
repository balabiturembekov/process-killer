use sysinfo::Process;

pub trait MatchStrategy {
    fn is_match(&self, process: &Process) -> bool;
}

pub struct SubstringMatch {
    target_lower: Vec<u8>,
}

impl SubstringMatch {
    pub fn new(target: &str) -> Self {
        Self {
            target_lower: target
                .bytes()
                .map(|byte| byte.to_ascii_lowercase())
                .collect(),
        }
    }
}

fn contains_ascii_case_insensitive(haystack: &[u8], needle_lower: &[u8]) -> bool {
    if needle_lower.is_empty() || haystack.len() < needle_lower.len() {
        return false;
    }

    haystack.windows(needle_lower.len()).any(|window| {
        window
            .iter()
            .zip(needle_lower)
            .all(|(candidate, expected)| candidate.to_ascii_lowercase() == *expected)
    })
}

impl MatchStrategy for SubstringMatch {
    fn is_match(&self, process: &Process) -> bool {
        if self.target_lower.is_empty() {
            return false;
        }

        let name_bytes = process.name().as_encoded_bytes();

        if contains_ascii_case_insensitive(name_bytes, &self.target_lower) {
            return true;
        }

        if let Some(exe_path) = process.exe() {
            let path_bytes = exe_path.as_os_str().as_encoded_bytes();
            if contains_ascii_case_insensitive(path_bytes, &self.target_lower) {
                return true;
            }
        }
        process.cmd().iter().any(|arg| {
            let arg_bytes = arg.as_encoded_bytes();
            contains_ascii_case_insensitive(arg_bytes, &self.target_lower)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{MatchStrategy, SubstringMatch, contains_ascii_case_insensitive};
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

    #[test]
    fn empty_needle_never_matches() {
        assert!(!contains_ascii_case_insensitive(b"", b""));
        assert!(!contains_ascii_case_insensitive(b"ncalayer", b""));
    }

    #[test]
    fn substring_match_new_stores_lowercase_target_bytes() {
        let matcher = SubstringMatch::new("NCALayer");

        assert_eq!(matcher.target_lower, b"ncalayer");
    }

    #[test]
    fn byte_window_match_is_ascii_case_insensitive_without_haystack_allocation() {
        assert!(contains_ascii_case_insensitive(
            b"/Applications/NCALayer.app/Contents/MacOS/java",
            b"ncalayer",
        ));
        assert!(contains_ascii_case_insensitive(
            b"--profile=NcAlAyEr",
            b"ncalayer",
        ));
        assert!(!contains_ascii_case_insensitive(
            b"/Applications/SomeOther.app",
            b"ncalayer",
        ));
        assert!(!contains_ascii_case_insensitive(b"short", b"ncalayer"));
    }

    #[test]
    fn process_table_match_finds_current_test_process_and_rejects_garbage() {
        let current_pid = sysinfo::get_current_pid().expect("current pid should be available");
        let mut sys = System::new_all();
        let refresh_kind = ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::Always)
            .with_cmd(UpdateKind::Always);

        sys.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[current_pid]),
            true,
            refresh_kind,
        );

        let current_process = sys
            .process(current_pid)
            .expect("current test process should be visible");
        let process_name = current_process.name().to_string_lossy();
        let target = process_name
            .chars()
            .take(3)
            .collect::<String>()
            .to_ascii_uppercase();

        assert!(
            !target.is_empty(),
            "current process name should provide a searchable target"
        );
        assert!(!SubstringMatch::new("").is_match(current_process));
        assert!(SubstringMatch::new(&target).is_match(current_process));
        assert!(
            !SubstringMatch::new("definitely-not-a-real-process-name-9f6d2c1b")
                .is_match(current_process)
        );
    }
}
