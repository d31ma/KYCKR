use crate::settings::{LocalFolder, NumberRule, SettingFailure, SwitchSetting, WholeNumber};
use serde_json::Value;
use std::path::PathBuf;
use std::time::Duration;
use yckr_core::failure::Failure;

pub struct BodyFileSettings {
    pub folder: Option<PathBuf>,
    pub max_bytes: u64,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub most_at_once: u64,
    pub idle: Duration,
    pub slowest_bytes: u64,
    pub public: bool,
}

impl BodyFileSettings {
    pub const CODE: u16 = 2210;
    const GIB: u64 = 1 << 30;
    const TIB: u64 = 1 << 40;
    const PIB: u64 = 1 << 50;
    const FOLDER_POINTER: &'static str = "/yon/handlers/bodyfile/folder";
    const FOLDER_PROPERTY: &'static str = "handlers.bodyfile.folder";
    const PUBLIC_POINTER: &'static str = "/yon/handlers/bodyfile/public";
    const PUBLIC_PROPERTY: &'static str = "handlers.bodyfile.public";
    pub const MAX_BYTES: NumberRule = NumberRule {
        pointer: "/yon/handlers/bodyfile/maxbytes",
        property: "handlers.bodyfile.maxbytes",
        smallest: 1,
        largest: 5 * Self::TIB,
        default: Self::GIB,
        code: Self::CODE,
    };
    pub const TOTAL_BYTES: NumberRule = NumberRule {
        pointer: "/yon/handlers/bodyfile/totalbytes",
        property: "handlers.bodyfile.totalbytes",
        smallest: 1,
        largest: Self::PIB,
        default: 10 * Self::GIB,
        code: Self::CODE,
    };
    pub const FREE_BYTES: NumberRule = NumberRule {
        pointer: "/yon/handlers/bodyfile/freebytes",
        property: "handlers.bodyfile.freebytes",
        smallest: 0,
        largest: Self::PIB,
        default: 5 * Self::GIB,
        code: Self::CODE,
    };
    pub const MOST_AT_ONCE: NumberRule = NumberRule {
        pointer: "/yon/handlers/bodyfile/mostatonce",
        property: "handlers.bodyfile.mostatonce",
        smallest: 1,
        largest: 1024,
        default: 16,
        code: Self::CODE,
    };
    pub const IDLE_SECONDS: NumberRule = NumberRule {
        pointer: "/yon/handlers/bodyfile/idleseconds",
        property: "handlers.bodyfile.idleseconds",
        smallest: 1,
        largest: 300,
        default: 30,
        code: Self::CODE,
    };
    pub const SLOWEST_BYTES: NumberRule = NumberRule {
        pointer: "/yon/handlers/bodyfile/slowestbytes",
        property: "handlers.bodyfile.slowestbytes",
        smallest: 1,
        largest: Self::GIB,
        default: 1024,
        code: Self::CODE,
    };

    pub fn from_document(document: &Value) -> Result<Self, Failure> {
        let max_bytes = WholeNumber::read(document, &Self::MAX_BYTES)?;
        let total_bytes = WholeNumber::read(document, &Self::TOTAL_BYTES)?;
        Self::check_total(max_bytes, total_bytes)?;
        Ok(Self {
            folder: Self::folder(document)?,
            max_bytes,
            total_bytes,
            free_bytes: WholeNumber::read(document, &Self::FREE_BYTES)?,
            most_at_once: WholeNumber::read(document, &Self::MOST_AT_ONCE)?,
            idle: Duration::from_secs(WholeNumber::read(document, &Self::IDLE_SECONDS)?),
            slowest_bytes: WholeNumber::read(document, &Self::SLOWEST_BYTES)?,
            public: Self::public_switch().read(document)?,
        })
    }

    fn folder(document: &Value) -> Result<Option<PathBuf>, Failure> {
        let reader = LocalFolder {
            property: String::from(Self::FOLDER_PROPERTY),
            code: Self::CODE,
        };
        document
            .pointer(Self::FOLDER_POINTER)
            .map(|value| reader.read(value))
            .transpose()
    }

    fn public_switch() -> SwitchSetting {
        SwitchSetting {
            pointer: String::from(Self::PUBLIC_POINTER),
            property: String::from(Self::PUBLIC_PROPERTY),
            code: Self::CODE,
        }
    }

    fn check_total(max_bytes: u64, total_bytes: u64) -> Result<(), Failure> {
        if total_bytes >= max_bytes {
            return Ok(());
        }
        Err(SettingFailure::build(
            Self::CODE,
            Self::TOTAL_BYTES.property,
            "must be at least handlers.bodyfile.maxbytes.",
        ))
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::BodyFileSettings;
    use crate::answers::FileRoots;
    use crate::settings::NumberRule;
    use serde_json::{Value, json};
    use std::time::Duration;
    use yckr_source::application::ApplicationConfig;

    fn document(bodyfile: &Value) -> Value {
        json!({ "yon": { "handlers": { "bodyfile": bodyfile } } })
    }

    fn setting_name(rule: &NumberRule) -> &'static str {
        rule.property.trim_start_matches("handlers.bodyfile.")
    }

    fn read(rule: &NumberRule, value: &Value) -> Result<BodyFileSettings, String> {
        let mut bodyfile = json!({ "totalbytes": BodyFileSettings::TOTAL_BYTES.largest });
        bodyfile[setting_name(rule)] = value.clone();
        BodyFileSettings::from_document(&document(&bodyfile)).map_err(|failure| failure.to_string())
    }

    fn refused(rule: &NumberRule, value: &Value) -> String {
        let text = read(rule, value).err().expect("refused");
        assert!(text.contains("KY2210"), "{text}");
        assert!(text.contains(rule.property), "{text}");
        text
    }

    fn defaults() -> BodyFileSettings {
        BodyFileSettings::from_document(&json!({})).expect("defaults")
    }

    #[test]
    fn every_setting_has_its_default() {
        let settings = defaults();
        assert!(settings.folder.is_none());
        assert_eq!(settings.max_bytes, 1 << 30);
        assert_eq!(settings.total_bytes, 10 << 30);
        assert_eq!(settings.free_bytes, 5 << 30);
        assert_eq!(settings.most_at_once, 16);
        assert_eq!(settings.idle, Duration::from_secs(30));
        assert_eq!(settings.slowest_bytes, 1024);
        assert!(!settings.public);
    }

    #[test]
    fn maxbytes_accepts_its_smallest_and_largest() {
        let rule = BodyFileSettings::MAX_BYTES;
        assert_eq!(read(&rule, &json!(1)).expect("smallest").max_bytes, 1);
        assert_eq!(
            read(&rule, &json!(5_u64 << 40)).expect("largest").max_bytes,
            5 << 40
        );
    }

    #[test]
    fn maxbytes_refuses_zero_and_more_than_five_tib() {
        refused(&BodyFileSettings::MAX_BYTES, &json!(0));
        refused(&BodyFileSettings::MAX_BYTES, &json!((5_u64 << 40) + 1));
    }

    #[test]
    fn totalbytes_accepts_its_smallest_and_largest() {
        let small = json!({ "maxbytes": 1, "totalbytes": 1 });
        let settings = BodyFileSettings::from_document(&document(&small)).expect("smallest");
        assert_eq!(settings.total_bytes, 1);
        let rule = BodyFileSettings::TOTAL_BYTES;
        assert_eq!(
            read(&rule, &json!(1_u64 << 50))
                .expect("largest")
                .total_bytes,
            1 << 50
        );
    }

    #[test]
    fn totalbytes_below_maxbytes_is_refused() {
        let wrong = json!({ "maxbytes": 100, "totalbytes": 99 });
        let text = BodyFileSettings::from_document(&document(&wrong))
            .err()
            .expect("refused")
            .to_string();
        assert!(text.contains("KY2210"), "{text}");
        assert!(text.contains("handlers.bodyfile.totalbytes"), "{text}");
    }

    #[test]
    fn freebytes_accepts_zero_and_its_largest_and_refuses_text() {
        let rule = BodyFileSettings::FREE_BYTES;
        assert_eq!(read(&rule, &json!(0)).expect("smallest").free_bytes, 0);
        assert_eq!(
            read(&rule, &json!(1_u64 << 50))
                .expect("largest")
                .free_bytes,
            1 << 50
        );
        refused(&rule, &json!("5 GiB"));
    }

    #[test]
    fn mostatonce_accepts_one_to_1024() {
        let rule = BodyFileSettings::MOST_AT_ONCE;
        assert_eq!(read(&rule, &json!(1)).expect("smallest").most_at_once, 1);
        assert_eq!(
            read(&rule, &json!(1024)).expect("largest").most_at_once,
            1024
        );
        refused(&rule, &json!(1025));
    }

    #[test]
    fn idleseconds_accepts_one_to_300() {
        let rule = BodyFileSettings::IDLE_SECONDS;
        assert_eq!(
            read(&rule, &json!(1)).expect("smallest").idle,
            Duration::from_secs(1)
        );
        assert_eq!(
            read(&rule, &json!(300)).expect("largest").idle,
            Duration::from_mins(5)
        );
        refused(&rule, &json!(301));
    }

    #[test]
    fn slowestbytes_accepts_one_to_one_gib() {
        let rule = BodyFileSettings::SLOWEST_BYTES;
        assert_eq!(read(&rule, &json!(1)).expect("smallest").slowest_bytes, 1);
        assert_eq!(
            read(&rule, &json!(1 << 30)).expect("largest").slowest_bytes,
            1 << 30
        );
        refused(&rule, &json!(-1));
    }

    #[test]
    fn a_fraction_is_refused() {
        refused(&BodyFileSettings::MOST_AT_ONCE, &json!(1.5));
    }

    #[test]
    fn public_accepts_true_and_refuses_text() {
        let settings =
            BodyFileSettings::from_document(&document(&json!({ "public": true }))).expect("public");
        assert!(settings.public);
        let text = BodyFileSettings::from_document(&document(&json!({ "public": "yes" })))
            .err()
            .expect("refused")
            .to_string();
        assert!(text.contains("KY2210"), "{text}");
        assert!(text.contains("handlers.bodyfile.public"), "{text}");
    }

    fn folder_failure(path: &str) -> String {
        BodyFileSettings::from_document(&document(&json!({ "folder": path })))
            .err()
            .expect("refused")
            .to_string()
    }

    #[test]
    fn a_real_absolute_folder_is_accepted() {
        let folder = tempfile::tempdir().expect("folder");
        let text = folder.path().to_str().expect("text");
        let settings =
            BodyFileSettings::from_document(&document(&json!({ "folder": text }))).expect("folder");
        assert_eq!(settings.folder.as_deref(), Some(folder.path()));
    }

    #[test]
    fn a_relative_folder_is_refused() {
        let text = folder_failure("data/uploads");
        assert!(
            text.contains("KY2210") && text.contains("absolute"),
            "{text}"
        );
    }

    #[test]
    fn a_missing_folder_is_refused() {
        let folder = tempfile::tempdir().expect("folder");
        let missing = folder.path().join("missing");
        let text = folder_failure(missing.to_str().expect("text"));
        assert!(text.contains("KY2210") && text.contains("exists"), "{text}");
    }

    #[test]
    fn a_file_is_refused() {
        let folder = tempfile::tempdir().expect("folder");
        let file = folder.path().join("file");
        std::fs::write(&file, "x").expect("file");
        let text = folder_failure(file.to_str().expect("text"));
        assert!(
            text.contains("KY2210") && text.contains("not a file"),
            "{text}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_a_folder_is_refused() {
        let folder = tempfile::tempdir().expect("folder");
        let target = folder.path().join("target");
        std::fs::create_dir(&target).expect("target");
        let link = folder.path().join("link");
        std::os::unix::fs::symlink(&target, &link).expect("link");
        let text = folder_failure(link.to_str().expect("text"));
        assert!(text.contains("KY2210") && text.contains("link"), "{text}");
    }

    #[test]
    fn the_application_file_accepts_these_settings_today() {
        let project = tempfile::tempdir().expect("project");
        let uploads = tempfile::tempdir().expect("uploads");
        let uploads_text = uploads.path().to_str().expect("text");
        let settings = json!({
            "handlers": {
                "bodyfile": { "folder": uploads_text, "maxbytes": 2048, "totalbytes": 4096,
                    "freebytes": 0, "mostatonce": 2, "idleseconds": 5, "slowestbytes": 10,
                    "public": true },
                "files": { "media": { "folder": uploads_text, "inline": true } },
                "jobs": { "folder": "data/jobs", "keep": 10 }
            }
        });
        std::fs::create_dir_all(project.path().join("server")).expect("server");
        std::fs::write(
            project.path().join("server/application.json"),
            settings.to_string(),
        )
        .expect("application.json");
        let application = ApplicationConfig::load(project.path()).expect("application");
        let text = application.handler_json().expect("handler settings");
        let document: Value = serde_json::from_str(text).expect("document");
        let bodyfile = BodyFileSettings::from_document(&document).expect("bodyfile");
        assert_eq!(bodyfile.max_bytes, 2048);
        assert!(bodyfile.public);
        let roots = FileRoots::from_document(&document).expect("files");
        assert!(roots.get("media").expect("media").inline);
    }
}
