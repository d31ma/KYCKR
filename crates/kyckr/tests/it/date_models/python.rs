use super::DateProject;
use serde_json::json;

struct PythonDates;

impl PythonDates {
    const PROGRAM: &'static str = "python3";
    const STOP: (&'static str, &'static str) = (
        "server/models/Stop.py",
        r"from dataclasses import dataclass
from datetime import date


@dataclass
class Stop:
    name: str
    day: date
",
    );
    const VISIT: (&'static str, &'static str) = (
        "server/models/Visit.py",
        r"from dataclasses import dataclass
from datetime import date, datetime, time
from models import Stop


@dataclass
class Visit:
    begins: datetime
    day: date
    opens: time
    stop: Stop
    holidays: list[date]
    ends: datetime | None = None
",
    );
    const VISITS: (&'static str, &'static str) = (
        "server/controllers/VisitsController.py",
        r#"from datetime import date, timedelta
from typing import Annotated
from models import Stop, Visit


@request_route("/visits")
@public
class VisitsController:
    _DAY = timedelta(days=1)

    @post_route
    def post_visit(self, visit: Annotated[Visit, from_body]) -> Visit:
        return Visit(
            visit.begins + self._DAY,
            visit.day + self._DAY,
            visit.opens.replace(minute=0),
            Stop(visit.stop.name, visit.stop.day + self._DAY),
            self._next_days(visit.holidays),
            self._next_end(visit),
        )

    @post_route("/days")
    def post_days(self, days: Annotated[list[date], from_body]) -> list[date]:
        return self._next_days(days)

    @stream_route("/stops")
    def stream_stops(self):
        yield from self._stops(date(2026, 12, 31))

    def _next_days(self, days):
        return [day + self._DAY for day in days]

    def _next_end(self, visit):
        return None if visit.ends is None else visit.ends + self._DAY

    def _stops(self, day):
        yield Stop("gate", day)
        yield Stop("hall", day + self._DAY)
"#,
    );
    const DAYS: (&'static str, &'static str) = (
        "server/controllers/DaysController.py",
        r#"from datetime import date, datetime, time, timedelta
from typing import Annotated


@request_route("/days")
@public
class DaysController:
    _DAY = timedelta(days=1)

    @get_route("/{day}")
    def get_day(self, day: Annotated[date, from_path]) -> date:
        return day + self._DAY

    @get_route("/opening/{day}")
    def get_opening(
        self,
        day: Annotated[date, from_path],
        opens: Annotated[time, from_query],
        ends: Annotated[datetime | None, from_query],
    ) -> list[datetime]:
        begins = datetime.combine(day, opens)
        return [begins, self._next_end(begins, ends)]

    @get_route("/list/all")
    def get_days(self, days: Annotated[list[date], from_query]) -> list[date]:
        return self._next_days(days)

    def _next_end(self, begins, ends):
        return begins + self._DAY if ends is None else ends + self._DAY

    def _next_days(self, days):
        return [day + self._DAY for day in days]
"#,
    );
    const SOCKET: (&'static str, &'static str) = (
        "server/controllers/StopsController.py",
        r#"from datetime import timedelta
from models import Stop


@socket_route("/stops")
@public
class StopsController:
    _DAY = timedelta(days=1)

    @on_message
    def on_message(self, session, stop: Stop):
        session.send(Stop(stop.name, stop.day + self._DAY))
"#,
    );
    const WORKER: (&'static str, &'static str) = (
        "server/workers/stop.py",
        r#"from datetime import timedelta
from models import Stop


@job({"mostseconds":60})
class Handler:
    @staticmethod
    def POST(stop: Stop):
        return Stop(stop.name, stop.day + timedelta(days=1))
"#,
    );
    const HTTP: DateProject = DateProject {
        program: Self::PROGRAM,
        files: &[Self::STOP, Self::VISIT, Self::VISITS],
    };
    const REQUEST: DateProject = DateProject {
        program: Self::PROGRAM,
        files: &[Self::DAYS],
    };
    const MESSAGES: DateProject = DateProject {
        program: Self::PROGRAM,
        files: &[Self::STOP, Self::SOCKET],
    };
    const JOB: DateProject = DateProject {
        program: Self::PROGRAM,
        files: &[Self::STOP, Self::WORKER],
    };
}

#[tokio::test]
async fn a_python_controller_takes_and_answers_real_dates() {
    PythonDates::HTTP
        .assert_posts(
            "/visits",
            &[
                (
                    r#"{"begins":"2026-12-31T18:22:30Z","day":"2024-02-28","opens":"08:30:15+01:00","stop":{"name":"gate","day":"2026-12-31"},"holidays":["2026-12-25","2027-02-28"]}"#,
                    r#"{"begins":"2027-01-01T18:22:30+00:00","day":"2024-02-29","opens":"08:00:15+01:00","stop":{"name":"gate","day":"2027-01-01"},"holidays":["2026-12-26","2027-03-01"],"ends":null}"#,
                ),
                (
                    r#"{"begins":"2026-12-31T18:22:30.123456789","day":"2026-12-31","opens":"08:30","stop":{"name":"gate","day":"2026-12-31"},"holidays":[],"ends":"2026-12-31T19:00-05:00"}"#,
                    r#"{"begins":"2027-01-01T18:22:30.123456","day":"2027-01-01","opens":"08:00:00","stop":{"name":"gate","day":"2027-01-01"},"holidays":[],"ends":"2027-01-01T19:00:00-05:00"}"#,
                ),
            ],
        )
        .await;
}

#[tokio::test]
async fn a_python_controller_takes_and_answers_a_list_of_dates() {
    PythonDates::HTTP
        .assert_posts(
            "/visits/days",
            &[(r#"["2026-12-31"]"#, r#"["2027-01-01"]"#)],
        )
        .await;
}

#[tokio::test]
async fn a_wrong_date_is_refused_before_the_python_controller_runs() {
    let refused = "must be a date in ISO 8601 text, such as 2026-12-29";
    PythonDates::HTTP
        .assert_posts(
            "/visits/days",
            &[
                (r#"["2026-02-30"]"#, "HTTP/1.1 400"),
                (r#"["2026-02-30"]"#, refused),
            ],
        )
        .await;
}

#[tokio::test]
async fn a_python_stream_sends_dates() {
    PythonDates::HTTP
        .assert_stream(
            "/visits/stops",
            &[
                r#"data: {"name":"gate","day":"2026-12-31"}"#,
                r#"data: {"name":"hall","day":"2027-01-01"}"#,
            ],
        )
        .await;
}

#[tokio::test]
async fn a_python_socket_takes_and_sends_dates() {
    PythonDates::MESSAGES
        .assert_message(
            "/stops",
            r#"{"name":"gate","day":"2026-12-31"}"#,
            r#"{"name":"gate","day":"2027-01-01"}"#,
        )
        .await;
}

#[tokio::test]
async fn a_python_job_takes_and_answers_dates() {
    PythonDates::JOB
        .assert_job(
            PythonDates::WORKER.0,
            json!({"name": "gate", "day": "2026-12-31"}),
            json!({"name": "gate", "day": "2027-01-01"}),
        )
        .await;
}

#[tokio::test]
async fn a_python_route_reads_real_dates_from_the_path_and_the_query() {
    PythonDates::REQUEST
        .assert_gets(&[
            ("/days/2024-02-28", r#""2024-02-29""#),
            (
                "/days/opening/2026-12-31?opens=08:30",
                r#"["2026-12-31T08:30:00","2027-01-01T08:30:00"]"#,
            ),
            (
                "/days/opening/2026-12-31?opens=08:30&ends=2026-12-31T19:00:00%2B01:00",
                r#"["2026-12-31T08:30:00","2027-01-01T19:00:00+01:00"]"#,
            ),
            (
                "/days/list/all?days=2026-12-25&days=2027-02-28",
                r#"["2026-12-26","2027-03-01"]"#,
            ),
        ])
        .await;
}

#[tokio::test]
async fn wrong_date_text_in_a_path_or_a_query_answers_400() {
    PythonDates::REQUEST
        .assert_gets(&[
            ("/days/2026-02-30", "HTTP/1.1 400"),
            ("/days/opening/2026-12-31?opens=25:00", "HTTP/1.1 400"),
            (
                "/days/list/all?days=2026-12-25&days=tomorrow",
                "HTTP/1.1 400",
            ),
        ])
        .await;
}
