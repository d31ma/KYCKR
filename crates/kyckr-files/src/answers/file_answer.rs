use super::{
    ByteRange, Conditions, ContentKind, FileBody, FileRefusal, FileReply, FileRequest, FileRoot,
    OpenedFile, PathCheck, RangeChoice, SafetyHeaders, Validators,
};

pub struct FileAnswer;

impl FileAnswer {
    const FULL: u16 = 200;
    const PART: u16 = 206;
    const NOT_MODIFIED: u16 = 304;
    const OUTSIDE: u16 = 416;

    pub fn prepare(
        root: &FileRoot,
        path: &str,
        request: &FileRequest,
    ) -> Result<FileReply, FileRefusal> {
        let relative = PathCheck::relative(path)?;
        let opened = OpenedFile::open(root, &relative)?;
        let validators = Validators::of(&opened);
        let kind = ContentKind::choose(path, request.handler_type.as_deref(), root.active_types);
        let mut headers = SafetyHeaders::for_file(path, root.inline, &kind);
        headers.push((String::from("etag"), validators.etag.clone()));
        headers.push((
            String::from("last-modified"),
            validators.last_modified.clone(),
        ));
        let choice = Self::choice(request, &validators, opened.length);
        Self::reply(opened, choice, headers, request.head)
    }

    fn choice(request: &FileRequest, validators: &Validators, length: u64) -> Option<RangeChoice> {
        if Conditions::not_modified(request, validators) {
            return None;
        }
        Some(Self::range(request, validators, length))
    }

    fn range(request: &FileRequest, validators: &Validators, length: u64) -> RangeChoice {
        let header = request
            .range
            .as_deref()
            .filter(|_| Conditions::range_allowed(request, validators));
        ByteRange::choose(header, length)
    }

    fn reply(
        opened: OpenedFile,
        choice: Option<RangeChoice>,
        headers: Vec<(String, String)>,
        head: bool,
    ) -> Result<FileReply, FileRefusal> {
        match choice {
            None => Ok(Self::empty(Self::NOT_MODIFIED, headers)),
            Some(RangeChoice::Outside) => Ok(Self::outside(opened.length, headers)),
            Some(RangeChoice::Full) => {
                let end = opened.length.checked_sub(1);
                Self::with_body(opened, Self::FULL, (0, end), headers, head)
            }
            Some(RangeChoice::Part { start, end }) => {
                Self::with_body(opened, Self::PART, (start, Some(end)), headers, head)
            }
        }
    }

    fn empty(status: u16, headers: Vec<(String, String)>) -> FileReply {
        FileReply {
            status,
            headers,
            body: None,
        }
    }

    fn outside(length: u64, mut headers: Vec<(String, String)>) -> FileReply {
        headers.push((String::from("content-range"), format!("bytes */{length}")));
        headers.push((String::from("content-length"), String::from("0")));
        Self::empty(Self::OUTSIDE, headers)
    }

    fn with_body(
        opened: OpenedFile,
        status: u16,
        (start, end): (u64, Option<u64>),
        mut headers: Vec<(String, String)>,
        head: bool,
    ) -> Result<FileReply, FileRefusal> {
        let count = end.map_or(0, |last| last - start + 1);
        headers.push((String::from("content-length"), count.to_string()));
        Self::push_content_range(&mut headers, status, (start, end), opened.length);
        let body = Self::body(opened, start, count, head)?;
        Ok(FileReply {
            status,
            headers,
            body,
        })
    }

    fn push_content_range(
        headers: &mut Vec<(String, String)>,
        status: u16,
        (start, end): (u64, Option<u64>),
        length: u64,
    ) {
        if status == Self::PART {
            let last = end.unwrap_or(start);
            headers.push((
                String::from("content-range"),
                format!("bytes {start}-{last}/{length}"),
            ));
        }
    }

    fn body(
        opened: OpenedFile,
        start: u64,
        count: u64,
        head: bool,
    ) -> Result<Option<FileBody>, FileRefusal> {
        if head {
            return Ok(None);
        }
        FileBody::starting_at(opened.file, start, count)
            .map(Some)
            .map_err(|_| FileRefusal::because("the file cannot be read"))
    }
}
