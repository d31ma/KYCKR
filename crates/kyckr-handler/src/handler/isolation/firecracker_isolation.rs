use super::YonIsolationPolicy;
use super::property_names::PropertyNames;
use crate::Failure;
use crate::KyckrCode;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use yckr_contracts::HandlerRequest;
use yckr_core::failure::diagnostic;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FirecrackerIsolation {
    pub(super) driver: PathBuf,
    pub(super) pool: String,
    pub(super) vcpus: u8,
    pub(super) memory_mib: u32,
}

impl FirecrackerIsolation {
    const DEFAULT_POOL: &str = "default";
    const DEFAULT_VCPUS: u8 = 1;
    const DEFAULT_MEMORY_MIB: u32 = 256;
    const MIN_MEMORY_MIB: u32 = 128;
    const MAX_MEMORY_MIB: u32 = 32_768;
    const MAX_VCPUS: u8 = 32;
    const MAX_POOL_BYTES: usize = 64;
    const POOL_SYMBOLS: &'static [u8] = b"_-";

    pub(super) fn from_lookup<F>(lookup: &F) -> Result<Self, Failure>
    where
        F: Fn(&str) -> Option<OsString>,
    {
        Self::check_host()?;
        let driver = Self::required_unicode(lookup, PropertyNames::DRIVER).map(PathBuf::from)?;
        Self::validate_driver(&driver)?;
        let pool = Self::pool_from_lookup(lookup)?;
        let vcpus = YonIsolationPolicy::parse_number(
            YonIsolationPolicy::optional_unicode(lookup, PropertyNames::VCPUS)?,
            PropertyNames::VCPUS,
            Self::DEFAULT_VCPUS,
            1,
            Self::MAX_VCPUS,
        )?;
        let memory_mib = YonIsolationPolicy::parse_number(
            YonIsolationPolicy::optional_unicode(lookup, PropertyNames::MEMORY)?,
            PropertyNames::MEMORY,
            Self::DEFAULT_MEMORY_MIB,
            Self::MIN_MEMORY_MIB,
            Self::MAX_MEMORY_MIB,
        )?;
        Self::require_denied_egress(lookup)?;
        Ok(Self {
            driver,
            pool,
            vcpus,
            memory_mib,
        })
    }

    pub(crate) fn driver(&self) -> &Path {
        &self.driver
    }

    pub(crate) fn append_arguments(&self, command: &mut tokio::process::Command) {
        command
            .arg("invoke")
            .arg("--protocol")
            .arg(Self::protocol())
            .arg("--pool")
            .arg(&self.pool)
            .arg("--vcpus")
            .arg(self.vcpus.to_string())
            .arg("--memory-mib")
            .arg(self.memory_mib.to_string())
            .arg("--egress")
            .arg("deny");
    }

    fn protocol() -> String {
        format!("handler-v{}", HandlerRequest::PROTOCOL_VERSION)
    }

    fn check_host() -> Result<(), Failure> {
        if cfg!(windows) {
            return Err(Failure::one(diagnostic(
                KyckrCode::from_number(2010),
                format!(
                    "{} 'firecracker' is refused on Windows: KYCKR cannot check there that the driver is executable only by its owner, and Firecracker needs a Linux host with KVM.",
                    PropertyNames::MODE
                ),
                Some(String::from(
                    "Set handlers.isolation.mode to 'process' on Windows, or run the server on a qualified Linux host for Firecracker isolation.",
                )),
                None,
            )));
        }
        Ok(())
    }

    fn pool_from_lookup<F>(lookup: &F) -> Result<String, Failure>
    where
        F: Fn(&str) -> Option<OsString>,
    {
        let pool = YonIsolationPolicy::optional_unicode(lookup, PropertyNames::POOL)?
            .unwrap_or_else(|| String::from(Self::DEFAULT_POOL));
        Self::check_pool(&pool)?;
        Ok(pool)
    }

    fn check_pool(pool: &str) -> Result<(), Failure> {
        if pool.is_empty()
            || pool.len() > Self::MAX_POOL_BYTES
            || !pool.bytes().all(Self::pool_byte)
        {
            return Err(YonIsolationPolicy::configuration_failure(format!(
                "{} must contain 1 to 64 ASCII letters, digits, underscores, or hyphens.",
                PropertyNames::POOL
            )));
        }
        Ok(())
    }

    fn pool_byte(byte: u8) -> bool {
        byte.is_ascii_alphanumeric() || Self::POOL_SYMBOLS.contains(&byte)
    }

    fn require_denied_egress<F>(lookup: &F) -> Result<(), Failure>
    where
        F: Fn(&str) -> Option<OsString>,
    {
        let egress = YonIsolationPolicy::optional_unicode(lookup, PropertyNames::EGRESS)?
            .unwrap_or_else(|| String::from("deny"));
        if egress != "deny" {
            return Err(YonIsolationPolicy::configuration_failure(format!(
                "{} currently supports only 'deny'.",
                PropertyNames::EGRESS
            )));
        }
        Ok(())
    }

    fn required_unicode<F>(lookup: &F, name: &str) -> Result<String, Failure>
    where
        F: Fn(&str) -> Option<OsString>,
    {
        YonIsolationPolicy::optional_unicode(lookup, name)?.ok_or_else(|| {
            YonIsolationPolicy::configuration_failure(format!(
                "{name} is required when {} is 'firecracker'.",
                PropertyNames::MODE
            ))
        })
    }

    fn validate_driver(driver: &Path) -> Result<(), Failure> {
        let driver_name = PropertyNames::DRIVER;
        Self::check_absolute_driver(driver)?;
        let metadata = fs::symlink_metadata(driver).map_err(|error| {
            YonIsolationPolicy::configuration_failure(format!(
                "Cannot inspect {driver_name}: {error}"
            ))
        })?;
        Self::check_regular_driver(&metadata)?;
        #[cfg(unix)]
        Self::check_driver_is_executable(&metadata)?;
        #[cfg(unix)]
        Self::check_driver_is_not_shared_writable(&metadata)?;
        Ok(())
    }

    fn check_absolute_driver(driver: &Path) -> Result<(), Failure> {
        if !driver.is_absolute() {
            return Err(YonIsolationPolicy::configuration_failure(format!(
                "{} must be an absolute path.",
                PropertyNames::DRIVER
            )));
        }
        Ok(())
    }

    fn check_regular_driver(metadata: &fs::Metadata) -> Result<(), Failure> {
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(YonIsolationPolicy::configuration_failure(format!(
                "{} must name a regular, non-symlinked file.",
                PropertyNames::DRIVER
            )));
        }
        Ok(())
    }

    #[cfg(unix)]
    fn check_driver_is_executable(metadata: &fs::Metadata) -> Result<(), Failure> {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o111 == 0 {
            return Err(YonIsolationPolicy::configuration_failure(format!(
                "{} is not executable.",
                PropertyNames::DRIVER
            )));
        }
        Ok(())
    }

    #[cfg(unix)]
    fn check_driver_is_not_shared_writable(metadata: &fs::Metadata) -> Result<(), Failure> {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o022 != 0 {
            return Err(YonIsolationPolicy::configuration_failure(format!(
                "{} must not be writable by its group or other users.",
                PropertyNames::DRIVER
            )));
        }
        Ok(())
    }
}
