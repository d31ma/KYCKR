use yckr_contracts::HandlerRequest;

pub(in crate::server) struct EventIds {
    next: u64,
}

impl EventIds {
    pub(in crate::server) const BAD_VALUE: &'static str =
        "Last-Event-ID must be a whole number of 1 to 20 digits.";
    const LAST_EVENT_ID: &'static str = "last-event-id";
    const QUERY_NAME: &'static str = "lastEventId";
    const MOST_DIGITS: usize = 20;
    const FIRST: u64 = 1;

    pub(in crate::server) fn after_request(
        request: &mut HandlerRequest,
    ) -> Result<Self, &'static str> {
        let value = Self::requested(request);
        let last = Self::checked(value.as_deref())?;
        Self::share_with_handler(request, value);
        let next = last.map_or(Self::FIRST, Self::following);
        Ok(Self { next })
    }

    pub(in crate::server) fn take(&mut self) -> u64 {
        let id = self.next;
        self.next = Self::following(id);
        id
    }

    fn requested(request: &HandlerRequest) -> Option<String> {
        Self::header_value(request).or_else(|| Self::query_value(request))
    }

    fn header_value(request: &HandlerRequest) -> Option<String> {
        request.headers.get(Self::LAST_EVENT_ID)?.first().cloned()
    }

    fn query_value(request: &HandlerRequest) -> Option<String> {
        let (_, query) = request.target.as_deref()?.split_once('?')?;
        query.split('&').find_map(Self::query_pair)
    }

    fn query_pair(pair: &str) -> Option<String> {
        let (name, value) = pair.split_once('=')?;
        (name == Self::QUERY_NAME).then(|| value.to_owned())
    }

    fn checked(value: Option<&str>) -> Result<Option<u64>, &'static str> {
        value.map(Self::parse).transpose()
    }

    fn parse(value: &str) -> Result<u64, &'static str> {
        if !Self::well_formed(value) {
            return Err(Self::BAD_VALUE);
        }
        value.parse().map_err(|_| Self::BAD_VALUE)
    }

    fn well_formed(value: &str) -> bool {
        let sized = (1..=Self::MOST_DIGITS).contains(&value.len());
        let digits = value.bytes().all(|byte| byte.is_ascii_digit());
        [sized, digits] == [true, true]
    }

    fn share_with_handler(request: &mut HandlerRequest, value: Option<String>) {
        if let Some(value) = value {
            request
                .headers
                .insert(String::from(Self::LAST_EVENT_ID), vec![value]);
        }
    }

    fn following(id: u64) -> u64 {
        id.saturating_add(1)
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::EventIds;
    use yckr_contracts::{HandlerRequest, HttpMethod};

    fn request(header: Option<&str>, target: &str) -> HandlerRequest {
        let mut request = HandlerRequest::route("feed", "/feed", HttpMethod::Get);
        request.target = Some(String::from(target));
        if let Some(id) = header {
            request
                .headers
                .insert(String::from("last-event-id"), vec![String::from(id)]);
        }
        request
    }

    fn first_id(header: Option<&str>, target: &str) -> Result<u64, &'static str> {
        let mut request = request(header, target);
        EventIds::after_request(&mut request).map(|mut ids| ids.take())
    }

    fn handler_header(header: Option<&str>, target: &str) -> Option<Vec<String>> {
        let mut request = request(header, target);
        let _ids = EventIds::after_request(&mut request).expect("valid id");
        request.headers.get("last-event-id").cloned()
    }

    #[test]
    fn ids_start_at_one_without_a_last_event_id() {
        let mut request = request(None, "/feed");
        let mut ids = EventIds::after_request(&mut request).expect("ids");
        assert_eq!([ids.take(), ids.take()], [1, 2]);
        assert_eq!(handler_header(None, "/feed"), None);
    }

    #[test]
    fn the_header_alone_continues_after_its_id() {
        assert_eq!(first_id(Some("41"), "/feed"), Ok(42));
    }

    #[test]
    fn the_query_value_alone_continues_after_its_id_and_reaches_the_handler() {
        assert_eq!(first_id(None, "/feed?a=1&lastEventId=41"), Ok(42));
        assert_eq!(
            handler_header(None, "/feed?lastEventId=41"),
            Some(vec![String::from("41")])
        );
    }

    #[test]
    fn the_header_wins_over_the_query_value() {
        assert_eq!(first_id(Some("41"), "/feed?lastEventId=3"), Ok(42));
        assert_eq!(
            handler_header(Some("41"), "/feed?lastEventId=3"),
            Some(vec![String::from("41")])
        );
    }

    #[test]
    fn a_header_that_is_not_a_number_is_refused() {
        assert_eq!(first_id(Some("abc"), "/feed"), Err(EventIds::BAD_VALUE));
    }

    #[test]
    fn a_header_with_a_sign_or_spaces_is_refused() {
        assert_eq!(first_id(Some("+5"), "/feed"), Err(EventIds::BAD_VALUE));
        assert_eq!(first_id(Some(" 5"), "/feed"), Err(EventIds::BAD_VALUE));
    }

    #[test]
    fn a_query_value_longer_than_twenty_digits_is_refused() {
        let target = format!("/feed?lastEventId={}", "1".repeat(21));
        assert_eq!(first_id(None, &target), Err(EventIds::BAD_VALUE));
    }

    #[test]
    fn an_empty_query_value_is_refused() {
        assert_eq!(
            first_id(None, "/feed?lastEventId="),
            Err(EventIds::BAD_VALUE)
        );
    }

    #[test]
    fn twenty_digits_above_the_largest_number_are_refused() {
        assert_eq!(
            first_id(Some("99999999999999999999"), "/feed"),
            Err(EventIds::BAD_VALUE)
        );
    }
}
