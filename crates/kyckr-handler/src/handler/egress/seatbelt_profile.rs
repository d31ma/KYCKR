use super::CommandWrapper;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use yckr_core::external_command::{ToolError, ToolOutput, run};

pub(super) struct SeatbeltProfile;

impl SeatbeltProfile {
    const PROGRAM: &'static str = "/usr/bin/sandbox-exec";
    const PROFILE_SWITCH: &'static str = "-p";
    const CHECK_PROGRAM: &'static str = "/usr/bin/true";
    const CHECK_LIMIT: Duration = Duration::from_secs(5);
    const CHECK_OUTPUT_BYTES: usize = 4_096;

    pub(super) async fn wrapper(ports: &[u16]) -> Result<CommandWrapper, String> {
        let profile = Self::text(ports);
        Self::check(&profile).await?;
        Ok(CommandWrapper::new(
            PathBuf::from(Self::PROGRAM),
            vec![Self::PROFILE_SWITCH.into(), profile.into()],
        ))
    }

    pub(super) fn text(ports: &[u16]) -> String {
        ports.iter().fold(
            String::from(
                "(version 1)(allow default)(deny network*)(deny appleevent-send)(deny mach-lookup (global-name \"com.apple.coreservices.launchservicesd\") (global-name \"com.apple.nsurlsessiond\") (global-name-prefix \"com.apple.lsd.\"))",
            ),
            |mut profile, port| {
                let _ = write!(
                    profile,
                    "(allow network-outbound (remote ip \"localhost:{port}\"))"
                );
                profile
            },
        )
    }

    async fn check(profile: &str) -> Result<(), String> {
        let mut command = tokio::process::Command::new(Self::PROGRAM);
        command
            .args([Self::PROFILE_SWITCH, profile, Self::CHECK_PROGRAM])
            .stdin(Stdio::null());
        let result = run(&mut command, Self::CHECK_LIMIT, Self::CHECK_OUTPUT_BYTES).await;
        Self::checked(result)
    }

    fn checked(result: Result<ToolOutput, ToolError>) -> Result<(), String> {
        match result {
            Ok(output) if output.status.success() => Ok(()),
            Ok(_) => Err(format!("{} refused the network profile", Self::PROGRAM)),
            Err(error) => Err(format!("{} cannot start ({error})", Self::PROGRAM)),
        }
    }
}
