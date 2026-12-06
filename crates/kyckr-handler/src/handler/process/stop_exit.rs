use super::StopKind;
use std::process::ExitStatus;

pub(in crate::handler) struct StopExit;

impl StopExit {
    #[cfg(unix)]
    const INTERRUPT_SIGNAL: i32 = 2;
    #[cfg(unix)]
    const TERMINATE_SIGNAL: i32 = 15;
    #[cfg(windows)]
    const CONTROL_C_EXIT: u32 = 0xC000_013A;

    pub(in crate::handler) fn of(status: ExitStatus) -> Option<StopKind> {
        Self::kind_of(status)
    }

    #[cfg(unix)]
    fn kind_of(status: ExitStatus) -> Option<StopKind> {
        use std::os::unix::process::ExitStatusExt as _;
        Self::signal_kind(status.signal()?)
    }

    #[cfg(unix)]
    const fn signal_kind(signal: i32) -> Option<StopKind> {
        match signal {
            Self::INTERRUPT_SIGNAL => Some(StopKind::Interrupt),
            Self::TERMINATE_SIGNAL => Some(StopKind::Terminate),
            _ => None,
        }
    }

    #[cfg(windows)]
    fn kind_of(status: ExitStatus) -> Option<StopKind> {
        let code = status.code()?.cast_unsigned();
        (code == Self::CONTROL_C_EXIT).then_some(StopKind::Interrupt)
    }

    #[cfg(not(any(unix, windows)))]
    const fn kind_of(_status: ExitStatus) -> Option<StopKind> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{StopExit, StopKind};

    #[cfg(unix)]
    fn status(raw: i32) -> std::process::ExitStatus {
        use std::os::unix::process::ExitStatusExt as _;
        std::process::ExitStatus::from_raw(raw)
    }

    #[cfg(unix)]
    #[test]
    fn a_death_by_sigint_is_an_interrupt() {
        assert_eq!(StopExit::of(status(2)), Some(StopKind::Interrupt));
    }

    #[cfg(unix)]
    #[test]
    fn a_death_by_sigterm_is_a_terminate_request() {
        assert_eq!(StopExit::of(status(15)), Some(StopKind::Terminate));
    }

    #[cfg(unix)]
    #[test]
    fn a_death_by_sigkill_is_not_a_stop() {
        assert_eq!(StopExit::of(status(9)), None);
    }

    #[cfg(unix)]
    #[test]
    fn an_exit_code_of_130_is_not_a_stop() {
        assert_eq!(StopExit::of(status(130 << 8)), None);
    }

    #[cfg(unix)]
    #[test]
    fn an_exit_code_of_143_is_not_a_stop() {
        assert_eq!(StopExit::of(status(143 << 8)), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_clean_exit_is_not_a_stop() {
        assert_eq!(StopExit::of(status(0)), None);
    }

    #[cfg(windows)]
    #[test]
    fn the_console_control_exit_code_is_an_interrupt() {
        use std::os::windows::process::ExitStatusExt as _;
        let status = std::process::ExitStatus::from_raw(0xC000_013A);
        assert_eq!(StopExit::of(status), Some(StopKind::Interrupt));
    }

    #[cfg(windows)]
    #[test]
    fn exit_code_one_is_not_a_stop() {
        use std::os::windows::process::ExitStatusExt as _;
        let status = std::process::ExitStatus::from_raw(1);
        assert_eq!(StopExit::of(status), None);
    }
}
