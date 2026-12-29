pub(super) struct StartedJobLanguage {
    pub(super) extension: &'static str,
    pub(super) program: (&'static str, &'static str),
    pub(super) model: (&'static str, &'static str),
    pub(super) worker: &'static str,
    pub(super) copy: &'static str,
    pub(super) nothing: &'static str,
    pub(super) job: &'static str,
    pub(super) fails: &'static str,
    pub(super) saves_error_text: bool,
}
