use super::PageHead;
use crate::native::SiteSettings;

pub(super) struct PageFiles;

impl PageFiles {
    pub(super) const PATH: &'static str = ".tachyon/tac-files.js";
    const GRANT: &'static str = "files";
    const SOURCE: &'static str = include_str!("../template/tac-files.js");
    const SCRIPT_TAG: &'static str =
        r#"<script type="module" src="/.tachyon/tac-files.js" data-tachyon-runtime></script>"#;

    pub(super) fn wanted(site: &SiteSettings) -> bool {
        site.browser_apis.iter().any(|grant| grant == Self::GRANT)
    }

    pub(super) fn script() -> Vec<u8> {
        super::page_transfer::PageTransfer::script_with(Self::SOURCE)
    }

    pub(super) fn tag(site: &SiteSettings) -> String {
        let tags = [String::new(), Self::granted_tags(site)];
        tags[usize::from(Self::wanted(site))].clone()
    }

    fn granted_tags(site: &SiteSettings) -> String {
        let hosts = yckr_core::html_escape::escape(&site.outgoing_hosts.join(" "));
        format!(
            "<meta name=\"tachyon-outgoing-hosts\" content=\"{hosts}\">{}",
            Self::SCRIPT_TAG
        )
    }
}
