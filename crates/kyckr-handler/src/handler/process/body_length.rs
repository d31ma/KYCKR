use super::{BodyUse, ProcessFailure};
use crate::Failure;
use yckr_contracts::HandlerHeaders;

pub(super) struct BodyLength {
    declared: Option<u64>,
    received: u64,
    held: Option<Vec<u8>>,
}

impl BodyLength {
    const HEADER: &'static str = "content-length";

    pub(super) fn of(headers: &HandlerHeaders) -> Self {
        Self {
            declared: Self::declared(headers),
            received: 0,
            held: None,
        }
    }

    pub(super) fn without_invalid(headers: HandlerHeaders) -> HandlerHeaders {
        let declared = Self::declared(&headers);
        Self::keep_when(declared.is_some(), headers)
    }

    pub(super) fn apply(&mut self, body_use: BodyUse) {
        self.declared = self.declared.filter(|_| body_use == BodyUse::Answer);
    }

    pub(super) fn accept(&mut self, piece: Vec<u8>) -> Result<Option<Vec<u8>>, Failure> {
        self.received = self.received.saturating_add(Self::size(&piece));
        self.check_not_longer()?;
        Ok(self.hold_last(piece))
    }

    pub(super) fn finish(&mut self) -> Result<Option<Vec<u8>>, Failure> {
        self.check_not_shorter()?;
        Ok(self.held.take())
    }

    fn keep_when(valid: bool, mut headers: HandlerHeaders) -> HandlerHeaders {
        if !valid {
            headers.retain(|name, _| !name.eq_ignore_ascii_case(Self::HEADER));
        }
        headers
    }

    fn check_not_longer(&self) -> Result<(), Failure> {
        match self.declared {
            Some(declared) if self.received > declared => Err(ProcessFailure::body_length(
                &format!("The handler body is longer than its content-length of {declared}."),
            )),
            _ => Ok(()),
        }
    }

    fn check_not_shorter(&self) -> Result<(), Failure> {
        match self.declared {
            Some(declared) if self.received < declared => {
                Err(ProcessFailure::body_length(&format!(
                    "The handler body ended after {} bytes, but its content-length is {declared}.",
                    self.received
                )))
            }
            _ => Ok(()),
        }
    }

    fn hold_last(&mut self, piece: Vec<u8>) -> Option<Vec<u8>> {
        if self.declared != Some(self.received) {
            return Some(piece);
        }
        self.held.get_or_insert_default().extend(piece);
        None
    }

    fn declared(headers: &HandlerHeaders) -> Option<u64> {
        let values: Vec<&String> = headers
            .iter()
            .filter(|(name, _)| name.eq_ignore_ascii_case(Self::HEADER))
            .flat_map(|(_, values)| values)
            .collect();
        let single = <[&String; 1]>::try_from(values).ok()?;
        Self::number(single[0])
    }

    fn number(text: &str) -> Option<u64> {
        let digits = text.bytes().all(|byte| byte.is_ascii_digit());
        digits.then(|| text.parse().ok()).flatten()
    }

    fn size(piece: &[u8]) -> u64 {
        u64::try_from(piece.len()).unwrap_or(u64::MAX)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::{BodyLength, BodyUse};
    use yckr_contracts::HandlerHeaders;

    fn headers(values: &[&str]) -> HandlerHeaders {
        let values = values.iter().map(|value| String::from(*value)).collect();
        HandlerHeaders::from([(String::from("Content-Length"), values)])
    }

    #[test]
    fn the_piece_that_reaches_the_length_waits_for_the_end() {
        let mut length = BodyLength::of(&headers(&["5"]));
        assert_eq!(length.accept(vec![1, 2]).expect("fits"), Some(vec![1, 2]));
        assert_eq!(length.accept(vec![3, 4, 5]).expect("fits"), None);
        assert_eq!(length.accept(Vec::new()).expect("fits"), None);
        assert_eq!(length.finish().expect("complete"), Some(vec![3, 4, 5]));
    }

    #[test]
    fn a_piece_past_the_length_fails_and_the_last_piece_is_never_given() {
        let mut length = BodyLength::of(&headers(&["2"]));
        assert_eq!(length.accept(vec![1, 2]).expect("fits"), None);
        let failure = length.accept(vec![3]).expect_err("longer");
        assert!(failure.to_string().contains("KY2241"), "{failure}");
    }

    #[test]
    fn an_end_before_the_length_fails() {
        let mut length = BodyLength::of(&headers(&["3"]));
        assert_eq!(length.accept(vec![1]).expect("fits"), Some(vec![1]));
        let failure = length.finish().expect_err("shorter");
        assert!(failure.to_string().contains("KY2241"), "{failure}");
    }

    #[test]
    fn a_body_without_a_length_passes_every_piece() {
        let mut length = BodyLength::of(&HandlerHeaders::new());
        assert_eq!(length.accept(vec![1]).expect("fits"), Some(vec![1]));
        assert_eq!(length.finish().expect("complete"), None);
    }

    #[test]
    fn the_length_of_a_file_path_is_not_checked() {
        let mut length = BodyLength::of(&headers(&["2"]));
        length.apply(BodyUse::FilePath);
        assert_eq!(
            length.accept(vec![1, 2, 3]).expect("fits"),
            Some(vec![1, 2, 3])
        );
        assert_eq!(length.finish().expect("complete"), None);
    }

    #[test]
    fn only_one_plain_number_is_a_length() {
        assert_eq!(
            BodyLength::without_invalid(headers(&["12"])),
            headers(&["12"])
        );
        for values in [
            vec!["12", "12"],
            vec!["12, 12"],
            vec!["+5"],
            vec!["-1"],
            vec![""],
            vec!["99999999999999999999"],
        ] {
            let kept = BodyLength::without_invalid(headers(&values));
            assert!(kept.is_empty(), "{values:?}");
        }
    }
}
