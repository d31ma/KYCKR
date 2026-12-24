mod busy_operation;
mod collection_name;
mod document_commands;
mod fylo_input;
mod fylo_pipes;
mod fylo_process;
mod interruption;
mod live_input;
mod operation_timeout;
mod patch_queue;
mod queue_commands;
mod queue_name;
mod request_watch;
mod root_lock_wait;
mod scroll_page;
mod scroll_request;
mod scroll_snapshot;
mod scroll_snapshots;
mod sql_statement;
mod startup_requests;
mod stderr_tail;
mod storage_program;

use crate::KyckrCode;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde_json::{Map, Value, json};
use tokio::sync::Mutex;

use super::dialect::{
    is_simple_identifier, page_with_query_order, reject_count_page_or_order,
    sort_field_and_direction,
};
use super::{ManagedStorage, StoreCall, failure, object_keys, scalar, text};
use crate::Failure;
use busy_operation::BusyOperation;
pub(super) use collection_name::CollectionName;
use document_commands::DocumentCommands;
use futures_util::future::OptionFuture;
use fylo_process::FyloProcess;
use live_input::LiveInput;
use operation_timeout::OperationTimeout;
use patch_queue::{PatchAnswer, PatchQueue};
use queue_commands::QueueCommands;
use scroll_snapshots::ScrollSnapshots;
pub(super) use sql_statement::SqlStatement;
use startup_requests::StartupRequests;
pub use storage_program::StorageProgram;
use yckr_core::failure::diagnostic;
use yckr_core::sorted_json::SortedJson;

pub(super) struct FyloStore {
    root: PathBuf,
    operation_timeout: Duration,
    process: Mutex<Option<FyloProcess>>,
    busy: BusyOperation,
    first_requests: StartupRequests,
    live_input: LiveInput,
    patches: PatchQueue,
    closed: AtomicBool,
    scrolls: Mutex<ScrollSnapshots>,
}

impl FyloStore {
    const MAX_SCAN: usize = 10_000;
    const PROTOCOLS_WITH_V1_OPERATIONS: [u64; 2] = [1, 2];
    const MIN_SEND_TIME: Duration = Duration::from_millis(100);

    pub(super) async fn connect(settings: &Value) -> Result<Self, Failure> {
        object_keys(settings, &["driver", "url", "timeout"])?;
        let operation_timeout = OperationTimeout::from_settings(settings)?;
        let raw = text(settings, "url")?;
        let path = Self::root_path(raw)
            .ok_or_else(|| failure("BYCKR datasource URL must be an absolute path."))?;
        if path.contains('\0') || path.contains("..") {
            return Err(failure("BYCKR root path contains an unsafe segment."));
        }
        let root = std::fs::canonicalize(Path::new(path))
            .map(Self::without_verbatim_prefix)
            .map_err(|_| failure("BYCKR root directory must already exist."))?;
        if !root.is_dir() {
            return Err(failure("BYCKR root must be a directory."));
        }
        let mut process = FyloProcess::spawn(&root).map_err(FyloError::into_failure)?;
        let identity = process
            .handshake(&json!({ "op": "handshake" }))
            .await
            .map_err(FyloError::into_failure)?;
        if !Self::speaks_v1_operations(&identity) {
            return Err(failure(
                "BYCKR speaks an unsupported machine protocol version.",
            ));
        }
        Ok(Self {
            root,
            operation_timeout,
            process: Mutex::new(Some(process)),
            busy: BusyOperation::new(),
            first_requests: StartupRequests::new(),
            live_input: LiveInput::new(),
            patches: PatchQueue::new(),
            closed: AtomicBool::new(false),
            scrolls: Mutex::new(ScrollSnapshots::new()),
        })
    }

    fn listed_rows(listed: Vec<Value>) -> Result<Vec<Value>, Failure> {
        Self::refuse_oversized_rows(&listed)?;
        Self::refuse_rows_that_are_not_documents(&listed)?;
        Ok(listed)
    }

    fn refuse_oversized_rows(listed: &[Value]) -> Result<(), Failure> {
        let bytes = serde_json::to_vec(listed).map_or(usize::MAX, |encoded| encoded.len());
        if bytes > ManagedStorage::MAX_BYTES {
            return Err(failure(
                "BYCKR result exceeds the byte limit; paginate the query.",
            ));
        }
        Ok(())
    }

    fn refuse_rows_that_are_not_documents(listed: &[Value]) -> Result<(), Failure> {
        if !listed.iter().all(Value::is_object) {
            return Err(failure("BYCKR returned an unexpected document shape."));
        }
        Ok(())
    }

    fn speaks_v1_operations(identity: &Value) -> bool {
        identity["protocolVersion"]
            .as_u64()
            .is_some_and(|version| Self::PROTOCOLS_WITH_V1_OPERATIONS.contains(&version))
    }

    fn root_path(raw: &str) -> Option<&str> {
        let absolute = raw.starts_with('/') || (cfg!(windows) && raw.get(1..2) == Some(":"));
        absolute.then_some(raw)
    }

    fn without_verbatim_prefix(root: PathBuf) -> PathBuf {
        let drive_path = root
            .to_str()
            .and_then(|text| text.strip_prefix(r"\\?\"))
            .filter(|rest| rest.get(1..2) == Some(":"))
            .map(PathBuf::from);
        drive_path.unwrap_or(root)
    }

    pub(super) async fn execute(&self, command: &Value) -> Result<Value, Failure> {
        let operation = text(command, "operation")?;
        match operation {
            "sql" => return self.sql(command).await,
            "document" => return DocumentCommands::new(self).execute(command).await,
            "queue" => return QueueCommands::new(self).execute(command).await,
            _ => {}
        }
        object_keys(command, &ManagedStorage::REPOSITORY_COMMAND_KEYS)?;
        let collection = CollectionName::checked(text(command, "table")?)?;
        let id_field = identifier(text(command, "idField")?)?;
        match operation {
            "save" => self.save(command, collection, id_field).await,
            "delete" => self.delete(command, collection).await,
            "find" => {
                let page = command.get("page").cloned().unwrap_or(Value::Null);
                self.page(collection, id_field, Vec::new(), &page).await
            }
            "query" => self.query(command, collection, id_field).await,
            _ => Err(failure("Unsupported managed storage operation.")),
        }
    }

    pub(super) async fn close(&self) {
        self.closed.store(true, Ordering::Release);
        let closed = std::time::Instant::now();
        self.live_input.close();
        let slot = tokio::time::timeout(FyloProcess::SHUTDOWN_GRACE, self.process.lock()).await;
        let process = slot.ok().and_then(|mut slot| slot.take());
        OptionFuture::from(process.map(|process| process.close(closed))).await;
    }

    pub(super) fn operation_timeout(&self) -> Duration {
        self.operation_timeout
    }

    pub(super) fn deadline_failure(&self) -> Option<Failure> {
        let operation = self.busy.name()?;
        Some(Self::interrupted_failure(&operation))
    }

    fn interrupted_failure(operation: &str) -> Failure {
        let message = format!(
            "Managed storage operation deadline exceeded during BYCKR {operation}; the store-time budget is spent and writes may have committed. KYCKR stops that BYCKR process, and the next call waits until it has exited."
        );
        Failure::one(diagnostic(
            KyckrCode::from_number(2160),
            message,
            None,
            None,
        ))
    }

    async fn delete(&self, command: &Value, collection: &str) -> Result<Value, Failure> {
        let Some(id) = command.get("id") else {
            return Err(failure("Store delete requires an identifier."));
        };
        let id = document_id(id)?;
        let answer = self
            .call("delDoc", json!({ "collection": collection, "id": id }))
            .await;
        match answer {
            Ok(_) => Ok(json!(true)),
            Err(error) if error.missing() => Ok(json!(false)),
            Err(error) => Err(error.into_failure()),
        }
    }

    async fn save(
        &self,
        command: &Value,
        collection: &str,
        id_field: &str,
    ) -> Result<Value, Failure> {
        let value = command
            .get("value")
            .ok_or_else(|| failure("Store save requires an entity."))?;
        let data = value
            .as_object()
            .filter(|data| !data.is_empty() && data.len() <= 64)
            .ok_or_else(|| failure("Store save requires a bounded entity object."))?;
        let mut document = data.clone();
        let existing = document.remove(id_field);
        match existing {
            None | Some(Value::Null) => self.insert_document(collection, id_field, document).await,
            Some(id) => {
                let id = document_id(&id)?;
                self.update_document(collection, id_field, id, document)
                    .await
            }
        }
    }

    async fn insert_document(
        &self,
        collection: &str,
        id_field: &str,
        document: Map<String, Value>,
    ) -> Result<Value, Failure> {
        let request = json!({ "collection": collection, "data": Value::Object(document.clone()) });
        let id = self
            .call("putData", request)
            .await
            .map_err(FyloError::into_failure)?;
        let mut saved = document;
        saved.insert(id_field.to_owned(), id);
        Ok(Value::Object(saved))
    }

    async fn update_document(
        &self,
        collection: &str,
        id_field: &str,
        id: &str,
        document: Map<String, Value>,
    ) -> Result<Value, Failure> {
        let request =
            json!({ "collection": collection, "id": id, "newDoc": Value::Object(document) });
        self.call("patchDoc", request).await.map_err(|error| {
            if error.missing() {
                failure("BYCKR assigns identifiers; save a new entity without one.")
            } else {
                error.into_failure()
            }
        })?;
        let fetched = self
            .call("getDoc", json!({ "collection": collection, "id": id }))
            .await
            .map_err(FyloError::into_failure)?;
        let Some(saved) = rows_of(fetched, id_field)?.into_iter().next() else {
            return Err(failure("BYCKR did not return the saved document."));
        };
        Ok(saved)
    }

    async fn query(
        &self,
        command: &Value,
        collection: &str,
        id_field: &str,
    ) -> Result<Value, Failure> {
        let query = &command["query"];
        object_keys(query, &["kind", "where", "orderBy", "page"])?;
        let kind = text(query, "kind")?;
        let predicates = query["where"]
            .as_array()
            .filter(|items| items.len() <= 8)
            .ok_or_else(|| failure("Store query requires bounded predicates."))?;
        let (operators, in_predicates) = predicates_of(predicates)?;
        let alternatives = query_alternatives(operators, &in_predicates);
        if alternatives.is_empty() {
            return empty_query_result(kind);
        }
        let filter = alternatives_filter(&alternatives);
        let extra = in_predicates.into_iter().skip(1).collect::<Vec<_>>();
        if kind == "find" {
            let page = page_with_query_order(query)?;
            return self
                .page_filtered(collection, id_field, filter, extra, &page)
                .await;
        }
        reject_count_page_or_order(query)?;
        let limit = if kind == "exists" { 1 } else { Self::MAX_SCAN };
        let rows = self
            .scan(collection, id_field, filter, &extra, limit)
            .await?;
        match kind {
            "count" => Ok(json!(rows.len())),
            "exists" => Ok(json!(!rows.is_empty())),
            "delete" => self.delete_rows(collection, id_field, &rows).await,
            _ => Err(failure("Unsupported repository query kind.")),
        }
    }

    async fn delete_rows(
        &self,
        collection: &str,
        id_field: &str,
        rows: &[Value],
    ) -> Result<Value, Failure> {
        let mut deleted = 0_usize;
        for row in rows {
            let command = json!({ "id": row.get(id_field).cloned().unwrap_or(Value::Null) });
            let answer = self.delete(&command, collection).await?;
            deleted += usize::from(answer == json!(true));
        }
        Ok(json!(deleted))
    }

    async fn page(
        &self,
        collection: &str,
        id_field: &str,
        extra: Vec<(String, Vec<Value>)>,
        page: &Value,
    ) -> Result<Value, Failure> {
        self.page_filtered(collection, id_field, json!({}), extra, page)
            .await
    }

    async fn page_filtered(
        &self,
        collection: &str,
        id_field: &str,
        filter: Value,
        extra: Vec<(String, Vec<Value>)>,
        page: &Value,
    ) -> Result<Value, Failure> {
        let page = if page.is_null() {
            json!({})
        } else {
            page.clone()
        };
        object_keys(&page, &["page", "size", "sort", "offset"])?;
        let (offset, size) = page_offset_and_size(&page)?;
        let sort = sort_keys(&page, id_field)?;
        if offset + size > Self::MAX_SCAN {
            return Err(failure(
                "BYCKR pages are bounded to the first 10,000 matching documents.",
            ));
        }
        let mut rows = self
            .scan(collection, id_field, filter, &extra, Self::MAX_SCAN)
            .await?;
        rows.sort_by(|left, right| compare_by_sort_keys(left, right, &sort));
        Ok(Value::Array(
            rows.into_iter().skip(offset).take(size).collect(),
        ))
    }

    async fn scan(
        &self,
        collection: &str,
        id_field: &str,
        filter: Value,
        extra: &[(String, Vec<Value>)],
        limit: usize,
    ) -> Result<Vec<Value>, Failure> {
        let mut filter = filter;
        filter["$limit"] = json!(limit.min(Self::MAX_SCAN));
        let answer = self
            .call(
                "findDocs",
                json!({ "collection": collection, "query": filter }),
            )
            .await
            .map_err(FyloError::into_failure)?;
        let mut rows = Vec::new();
        for row in rows_of(answer, id_field)? {
            if matches_every_in_predicate(&row, extra) {
                rows.push(row);
            }
        }
        if rows.len() > Self::MAX_SCAN {
            return Err(failure(
                "BYCKR result exceeds the scan bound; narrow the query.",
            ));
        }
        Ok(rows)
    }

    async fn sql(&self, command: &Value) -> Result<Value, Failure> {
        object_keys(command, &["operation", "sql", "parameters", "mode"])?;
        let sql = text(command, "sql")?;
        if sql.contains('\0') || sql.contains(';') {
            return Err(failure(
                "BYCKR SQL takes one statement without control characters.",
            ));
        }
        let parameters = command["parameters"]
            .as_array()
            .filter(|parameters| parameters.len() <= 64)
            .ok_or_else(|| failure("SQL requires a bounded parameter array."))?;
        for value in parameters {
            scalar(value)?;
        }
        let rendered = SqlStatement::rendered(sql, parameters)?;
        let answer = self
            .call("executeSQL", json!({ "sql": rendered }))
            .await
            .map_err(FyloError::into_failure)?;
        let mode = text(command, "mode")?;
        match (mode, &answer) {
            ("rows", Value::Object(_) | Value::Array(_)) => {
                Ok(Value::Array(rows_of(answer, "id")?))
            }
            ("rows", _) => Ok(json!([])),
            (_, Value::Number(affected)) => Ok(json!({ "affectedRows": affected })),
            (_, Value::String(id)) => Ok(json!({ "affectedRows": 1, "id": id })),
            _ => Ok(json!({ "affectedRows": 0 })),
        }
    }

    async fn call(&self, operation: &str, fields: Value) -> Result<Value, FyloError> {
        let mut answers = self.call_together(vec![(operation, fields)]).await?;
        Ok(answers.pop().unwrap_or(Value::Null))
    }

    async fn patch(&self, collection: &str, id: &str, fields: Map<String, Value>) -> PatchAnswer {
        let answer = self.patches.add(collection, id, fields);
        let mut guard = StoreCall::waiting_behind(self.process.lock()).await;
        self.write_waiting_patches(&mut guard).await;
        drop(guard);
        PatchQueue::received(answer)
    }

    async fn write_waiting_patches(&self, guard: &mut Option<FyloProcess>) {
        for combined in self.patches.take_combined() {
            let answer = self.call_holding(guard, combined.requests()).await;
            combined.answer(&answer);
        }
    }

    async fn call_together(&self, requests: Vec<(&str, Value)>) -> Result<Vec<Value>, FyloError> {
        let mut guard = StoreCall::waiting_behind(self.process.lock()).await;
        self.call_holding(&mut guard, requests).await
    }

    async fn call_holding(
        &self,
        guard: &mut Option<FyloProcess>,
        requests: Vec<(&str, Value)>,
    ) -> Result<Vec<Value>, FyloError> {
        self.refuse_when_closed()?;
        let process = self.ready_process(guard).await?;
        self.send_each(process, requests).await
    }

    fn refuse_without_time(startup: bool) -> Result<(), FyloError> {
        let left = StoreCall::time_left(startup).unwrap_or(Duration::MAX);
        if left < Self::MIN_SEND_TIME {
            return Err(FyloError {
                code: String::from("ENOTSENT"),
            });
        }
        Ok(())
    }

    fn refuse_when_closed(&self) -> Result<(), FyloError> {
        if self.closed.load(Ordering::Acquire) {
            return Err(FyloError::protocol("BYCKR datasource is closed."));
        }
        Ok(())
    }

    async fn send_each(
        &self,
        process: &mut FyloProcess,
        requests: Vec<(&str, Value)>,
    ) -> Result<Vec<Value>, FyloError> {
        let mut answers = Vec::with_capacity(requests.len());
        for (operation, mut fields) in requests {
            fields["op"] = json!(operation);
            let target = StartupRequests::target_of(&fields);
            let startup = self.first_requests.is_first(&target);
            Self::refuse_without_time(startup)?;
            self.busy.mark(operation);
            let answer = process.request(operation, &fields, startup).await;
            self.busy.clear();
            self.first_requests.record(target, &answer);
            answers.push(answer?);
        }
        Ok(answers)
    }

    async fn ready_process<'slot>(
        &self,
        slot: &'slot mut Option<FyloProcess>,
    ) -> Result<&'slot mut FyloProcess, FyloError> {
        Self::stop_interrupted(slot).await;
        self.busy.clear();
        self.spawn_when_empty(slot)?;
        let process = slot
            .as_mut()
            .ok_or_else(|| FyloError::protocol("BYCKR subprocess is unavailable."))?;
        self.live_input.follow(process.input());
        Ok(process)
    }

    fn spawn_when_empty(&self, slot: &mut Option<FyloProcess>) -> Result<(), FyloError> {
        if slot.is_none() {
            *slot = Some(FyloProcess::spawn(&self.root)?);
            self.first_requests.restart();
        }
        Ok(())
    }

    async fn stop_interrupted(slot: &mut Option<FyloProcess>) {
        let Some(process) = slot.as_mut().filter(|process| process.must_stop()) else {
            return;
        };
        StoreCall::startup(process.wait_for_exit()).await;
        *slot = None;
    }
}

type InPredicate = (String, Vec<Value>);

fn predicates_of(predicates: &[Value]) -> Result<(Map<String, Value>, Vec<InPredicate>), Failure> {
    let mut operators = Map::new();
    let mut in_predicates = Vec::new();
    for predicate in predicates {
        object_keys(predicate, &["field", "operator", "value"])?;
        let field = identifier(text(predicate, "field")?)?;
        match text(predicate, "operator")? {
            "isNull" => {
                operators.insert(field.to_owned(), json!({ "$eq": null }));
            }
            "isNotNull" => {
                operators.insert(field.to_owned(), json!({ "$ne": null }));
            }
            "in" => {
                let values = in_predicate_values(predicate)?;
                in_predicates.push((field.to_owned(), values.clone()));
            }
            operator => {
                let condition = comparison_condition(predicate, operator)?;
                operators.insert(field.to_owned(), condition);
            }
        }
    }
    Ok((operators, in_predicates))
}

fn in_predicate_values(predicate: &Value) -> Result<&Vec<Value>, Failure> {
    let values = predicate["value"]
        .as_array()
        .filter(|values| values.len() <= 100)
        .ok_or_else(|| failure("In predicate requires a bounded array."))?;
    for value in values {
        scalar(value)?;
    }
    Ok(values)
}

fn comparison_condition(predicate: &Value, operator: &str) -> Result<Value, Failure> {
    let key = match operator {
        "eq" => "$eq",
        "ne" => "$ne",
        "lt" => "$lt",
        "lte" => "$lte",
        "gt" => "$gt",
        "gte" => "$gte",
        _ => return Err(failure("Unsupported repository comparison.")),
    };
    let value = predicate
        .get("value")
        .ok_or_else(|| failure("Comparison predicate requires a value."))?;
    scalar(value)?;
    Ok(json!({ key: value }))
}

fn query_alternatives(
    operators: Map<String, Value>,
    in_predicates: &[InPredicate],
) -> Vec<Map<String, Value>> {
    let Some((field, values)) = in_predicates.first() else {
        return vec![operators];
    };
    let mut alternatives = Vec::new();
    for value in values {
        let mut alternative = operators.clone();
        alternative.insert(field.clone(), json!({ "$eq": value }));
        alternatives.push(alternative);
    }
    alternatives
}

fn alternatives_filter(alternatives: &[Map<String, Value>]) -> Value {
    if alternatives.len() == 1 && alternatives[0].is_empty() {
        return json!({});
    }
    json!({ "$ops": alternatives })
}

fn empty_query_result(kind: &str) -> Result<Value, Failure> {
    match kind {
        "find" => Ok(json!([])),
        "count" | "delete" => Ok(json!(0)),
        "exists" => Ok(json!(false)),
        _ => Err(failure("Unsupported repository query kind.")),
    }
}

fn page_offset_and_size(page: &Value) -> Result<(usize, usize), Failure> {
    let index = page
        .get("page")
        .map_or(Some(0), Value::as_u64)
        .filter(|index| *index <= 1_000_000)
        .ok_or_else(|| failure("Invalid repository page."))?;
    let size = page
        .get("size")
        .map_or(Some(20), Value::as_u64)
        .filter(|size| *size > 0 && *size <= ManagedStorage::MAX_ROWS as u64)
        .ok_or_else(|| failure("Invalid repository page size."))?;
    let offset_mismatch = page
        .get("offset")
        .is_some_and(|offset| offset.as_u64() != Some(index * size));
    if offset_mismatch {
        return Err(failure("Invalid repository page offset."));
    }
    let offset =
        usize::try_from(index * size).map_err(|_| failure("Invalid repository page offset."))?;
    let size = usize::try_from(size).map_err(|_| failure("Invalid repository page size."))?;
    Ok((offset, size))
}

fn sort_keys(page: &Value, id_field: &str) -> Result<Vec<(String, bool)>, Failure> {
    let mut sort = Vec::new();
    if let Some(items) = page.get("sort") {
        let items = items
            .as_array()
            .filter(|sort| sort.len() <= 5)
            .ok_or_else(|| failure("Invalid repository sorting."))?;
        for item in items {
            let (field, direction) = sort_field_and_direction(item)?;
            let descending = match direction {
                "asc" => false,
                "desc" => true,
                _ => return Err(failure("Invalid repository sort direction.")),
            };
            sort.push((identifier(field)?.to_owned(), descending));
        }
    }
    if sort.is_empty() {
        sort.push((id_field.to_owned(), false));
    }
    Ok(sort)
}

fn compare_by_sort_keys(
    left: &Value,
    right: &Value,
    sort: &[(String, bool)],
) -> std::cmp::Ordering {
    for (field, descending) in sort {
        let ordering = compare(&left[field], &right[field]);
        if ordering == std::cmp::Ordering::Equal {
            continue;
        }
        if *descending {
            return ordering.reverse();
        }
        return ordering;
    }
    std::cmp::Ordering::Equal
}

fn matches_every_in_predicate(row: &Value, in_predicates: &[InPredicate]) -> bool {
    for (field, values) in in_predicates {
        if !values.iter().any(|value| row[field] == *value) {
            return false;
        }
    }
    true
}

#[derive(Clone)]
struct FyloError {
    code: String,
}

impl FyloError {
    const NATIVE_NOT_FOUND: &'static str = "ENATIVE_NOT_FOUND";
    const PROGRAM_MISSING: &'static str = "EPROGRAM";

    fn protocol(_: &'static str) -> Self {
        Self {
            code: String::from("EPROTOCOL"),
        }
    }

    fn program_missing() -> Self {
        Self {
            code: String::from(Self::PROGRAM_MISSING),
        }
    }

    fn broke_process(&self) -> bool {
        matches!(self.code.as_str(), "EPROTOCOL" | Self::PROGRAM_MISSING)
    }

    fn root_locked(&self) -> bool {
        self.code == "EROOTLOCKED"
    }

    fn missing(&self) -> bool {
        matches!(self.code.as_str(), "EINVALIDDOCID" | "ENATIVE_NOT_FOUND")
    }

    fn read_found_no_collection(&self) -> bool {
        self.code == Self::NATIVE_NOT_FOUND
    }

    fn collection_missing(&self) -> bool {
        matches!(
            self.code.as_str(),
            "ENOTFOUND" | "ECOLLECTION_NOT_FOUND" | "ENATIVE_UNSAFE_PATH" | "ENATIVE_NOT_FOUND"
        )
    }

    fn into_failure(self) -> Failure {
        match self.code.as_str() {
            "EINVALIDDOCID" | "ENATIVE_NOT_FOUND" => failure("BYCKR document does not exist."),
            "ENOTFOUND" | "ECOLLECTION_NOT_FOUND" | "ENATIVE_UNSAFE_PATH" => {
                failure("BYCKR collection does not exist; create it before use.")
            }
            "EPROTOCOL" => {
                failure("BYCKR subprocess failed; the datasource reconnects on the next call.")
            }
            Self::PROGRAM_MISSING => {
                failure("The byckr program is not on PATH; install BYCKR to use this datasource.")
            }
            "ENOTSENT" => failure(
                "Managed storage operation deadline exceeded before the BYCKR request was sent; the store-time budget is spent and nothing was written.",
            ),
            code => Failure::one(yckr_core::failure::diagnostic(
                KyckrCode::from_number(2160),
                format!("BYCKR operation failed ({code})."),
                None,
                None,
            )),
        }
    }
}

fn rows_of(answer: Value, id_field: &str) -> Result<Vec<Value>, Failure> {
    if let Value::Array(listed) = answer {
        return FyloStore::listed_rows(listed);
    }
    let items = match answer {
        Value::Object(map) if map.contains_key("items") && map.contains_key("page") => {
            map["items"].clone()
        }
        other => other,
    };
    let Value::Object(items) = items else {
        return Err(failure("BYCKR returned an unexpected document shape."));
    };
    let mut rows = Vec::with_capacity(items.len());
    let mut bytes = 0;
    for (id, document) in SortedJson::owned_entries(items) {
        let Value::Object(mut document) = document else {
            continue;
        };
        document.insert(id_field.to_owned(), Value::String(id));
        let row = Value::Object(document);
        bytes += serde_json::to_vec(&row).map_or(0, |encoded| encoded.len());
        if bytes > ManagedStorage::MAX_BYTES {
            return Err(failure(
                "BYCKR result exceeds the byte limit; paginate the query.",
            ));
        }
        rows.push(row);
    }
    Ok(rows)
}

fn identifier(name: &str) -> Result<&str, Failure> {
    if !is_simple_identifier(name) {
        return Err(failure("Storage identifiers require simple ASCII names."));
    }
    Ok(name)
}

fn document_id(value: &Value) -> Result<&str, Failure> {
    value
        .as_str()
        .filter(|id| {
            !id.is_empty() && id.len() <= 64 && id.bytes().all(|byte| byte.is_ascii_alphanumeric())
        })
        .ok_or_else(|| failure("BYCKR identifiers are the TTIDs it assigns."))
}

fn compare(left: &Value, right: &Value) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (left, right) {
        (Value::Number(left), Value::Number(right)) => left
            .as_f64()
            .partial_cmp(&right.as_f64())
            .unwrap_or(Ordering::Equal),
        (Value::String(left), Value::String(right)) => left.cmp(right),
        (Value::Bool(left), Value::Bool(right)) => left.cmp(right),
        (Value::Null, Value::Null) => Ordering::Equal,
        (Value::Null, _) => Ordering::Less,
        (_, Value::Null) => Ordering::Greater,
        _ => Ordering::Equal,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{FyloStore, rows_of};

    #[test]
    fn protocol_one_and_protocol_two_both_keep_the_v1_operations() {
        assert!(FyloStore::speaks_v1_operations(
            &json!({"protocolVersion": 1})
        ));
        assert!(FyloStore::speaks_v1_operations(
            &json!({"protocolVersion": 2})
        ));
        assert!(!FyloStore::speaks_v1_operations(
            &json!({"protocolVersion": 3})
        ));
        assert!(!FyloStore::speaks_v1_operations(&json!({})));
    }

    #[test]
    fn rows_come_from_an_id_keyed_map_or_from_a_list_of_rows() {
        let keyed = rows_of(json!({"4W2": {"n": 2}, "4W1": {"n": 1}}), "id").ok();
        assert_eq!(
            keyed,
            Some(vec![
                json!({"id": "4W1", "n": 1}),
                json!({"id": "4W2", "n": 2})
            ])
        );
        let listed = rows_of(json!([{"id": "4W1", "n": 1}]), "id").ok();
        assert_eq!(listed, Some(vec![json!({"id": "4W1", "n": 1})]));
        assert!(rows_of(json!([1]), "id").is_err());
    }
}
