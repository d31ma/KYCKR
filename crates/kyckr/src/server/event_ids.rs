use yckr_contracts::HandlerRequest;

pub(in crate::server) struct EventIds {
    next: u64,
}

impl EventIds {
    const LAST_EVENT_ID: &'static str = "last-event-id";
    const FIRST: u64 = 1;

    pub(in crate::server) fn after_request(request: &HandlerRequest) -> Self {
        let next = Self::last_sent(request).map_or(Self::FIRST, Self::following);
        Self { next }
    }

    pub(in crate::server) fn take(&mut self) -> u64 {
        let id = self.next;
        self.next = Self::following(id);
        id
    }

    fn last_sent(request: &HandlerRequest) -> Option<u64> {
        request
            .headers
            .get(Self::LAST_EVENT_ID)?
            .first()?
            .trim()
            .parse()
            .ok()
    }

    fn following(id: u64) -> u64 {
        id.saturating_add(1)
    }
}

#[cfg(test)]
mod tests {
    use super::EventIds;
    use yckr_contracts::{HandlerRequest, HttpMethod};

    fn request(last_event_id: Option<&str>) -> HandlerRequest {
        let mut request = HandlerRequest::route("feed", "/feed", HttpMethod::Get);
        if let Some(id) = last_event_id {
            request
                .headers
                .insert(String::from("last-event-id"), vec![String::from(id)]);
        }
        request
    }

    #[test]
    fn ids_start_at_one_without_a_last_event_id() {
        let mut ids = EventIds::after_request(&request(None));
        assert_eq!([ids.take(), ids.take()], [1, 2]);
    }

    #[test]
    fn ids_continue_after_the_last_event_id() {
        let mut ids = EventIds::after_request(&request(Some(" 41 ")));
        assert_eq!(ids.take(), 42);
    }

    #[test]
    fn a_last_event_id_that_is_not_a_number_counts_as_absent() {
        let mut ids = EventIds::after_request(&request(Some("abc")));
        assert_eq!(ids.take(), 1);
    }
}
