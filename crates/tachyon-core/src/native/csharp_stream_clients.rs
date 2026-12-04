use super::held_service::HeldService;
use super::registry::NativeCompanionInput;
use super::swift_streams::SwiftStreams;
use crate::Failure;
use crate::KyckrCode;
use crate::events::{EventStream, HeldStreams};
use std::path::Path;
use yckr_core::event_module::EventModule;
use yckr_core::native_companion::NativeCompanion;
use yckr_core::sorted_json::SortedJson;

pub(super) struct CsharpStreamClients;

impl CsharpStreamClients {
    pub(super) const CSHARP: &'static str = "C#";
    pub(super) const FSHARP: &'static str = "F#";
    const TOO_MANY: &'static str = "A {language} service holds at most 16 @StreamRequest and @SocketRequest methods through its clients.";

    pub(super) fn page_streams(
        item: &NativeCompanionInput,
        language: NativeCompanion,
        events: &mut Option<EventModule>,
        path: &Path,
    ) -> Result<SwiftStreams, Failure> {
        let csharp = Self::take(item, language, events.as_mut(), path)?;
        let mut streams = SwiftStreams::held(language, events.as_ref(), (&item.class, path))?;
        streams.entries.push_str(&csharp);
        Ok(streams)
    }

    pub(super) fn take(
        item: &NativeCompanionInput,
        language: NativeCompanion,
        module: Option<&mut EventModule>,
        path: &Path,
    ) -> Result<String, Failure> {
        module
            .filter(|_| language == NativeCompanion::CSharp)
            .map_or_else(
                || Ok(String::new()),
                |module| Self::taken(item, module, path),
            )
    }

    fn taken(
        item: &NativeCompanionInput,
        module: &mut EventModule,
        path: &Path,
    ) -> Result<String, Failure> {
        let held = Self::held_clients(path, &module.source, &item.class);
        let service = HeldService {
            class: &item.class,
            language: Self::CSHARP,
            path,
        };
        Self::held_entries(module, &held, &service)
    }

    pub(super) fn held_entries(
        module: &mut EventModule,
        held: &[String],
        service: &HeldService<'_>,
    ) -> Result<String, Failure> {
        let names: Vec<String> = HeldStreams::clients(module, service.class)
            .iter()
            .map(|client| client.name.clone())
            .collect();
        let entries = Self::entries(module, held, service)?;
        Self::remove(module, &names);
        Ok(entries)
    }

    fn held_clients(path: &Path, source: &str, class: &str) -> Vec<String> {
        crate::template::required_fields::RequiredFields::constructed(path, source, class)
            .into_iter()
            .filter_map(|(_, declared)| declared.split_whitespace().last().map(str::to_owned))
            .collect()
    }

    fn entries(
        module: &EventModule,
        held: &[String],
        service: &HeldService<'_>,
    ) -> Result<String, Failure> {
        let clients = HeldStreams::clients(module, service.class);
        let streams = HeldStreams::held(&clients, held);
        if streams.len() > HeldStreams::MOST_STREAMS {
            let message = Self::TOO_MANY.replace("{language}", service.language);
            return Err(Self::failure(service.path, &message));
        }
        Ok(streams
            .into_iter()
            .map(|(client, stream)| Self::entry(client, stream))
            .collect())
    }

    fn remove(module: &mut EventModule, names: &[String]) {
        module
            .types
            .retain(|event_type| !names.contains(&event_type.name));
        module
            .methods
            .retain(|method| !names.contains(&method.owner));
    }

    fn entry(client: &str, stream: &EventStream) -> String {
        let description = serde_json::json!({
            "client": client,
            "path": stream.path,
            "event": stream.event,
            "socket": stream.socket,
            "models": stream.models,
        });
        let literal = serde_json::to_string(&SortedJson::text(&description)).unwrap_or_default();
        format!(
            "[\"__stream_{client}_{}\"] = TacMember.ClientStream({literal}),\n",
            stream.method
        )
    }

    fn failure(path: &Path, message: &str) -> Failure {
        yckr_core::native_tool_failure::native_tool_failure(
            KyckrCode::of(1405),
            &format!("{}: {message}", path.display()),
        )
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::super::registry::NativeCompanionInput;
    use super::CsharpStreamClients;
    use std::path::{Path, PathBuf};
    use yckr_core::native_companion::NativeCompanion;

    struct Samples;

    impl Samples {
        const PATH: &'static str = "client/services/ProbeService.cs";
        const CLIENT: &'static str = "[HTTPClient(\"/ticks\")]\npublic class TicksClient {\n    [StreamRequest]\n    public void Receive(Tick tick) {}\n}\n";

        fn input(web_assembly: bool, class: &str) -> NativeCompanionInput {
            NativeCompanionInput {
                snapshot_root: PathBuf::new(),
                language: NativeCompanion::CSharp,
                source: PathBuf::from(Self::PATH),
                service: String::from("probe"),
                class: String::from(class),
                web_assembly,
                application_provider: false,
            }
        }

        fn taken(source: &str, class: &str, web_assembly: bool) -> (String, Vec<String>) {
            let path = Path::new(Self::PATH);
            let mut module = crate::events::extract(path, source, "tac")
                .expect("events")
                .expect("module");
            let entries = CsharpStreamClients::take(
                &Self::input(web_assembly, class),
                NativeCompanion::CSharp,
                Some(&mut module),
                path,
            )
            .expect("entries");
            let left = module.types.iter().map(|kept| kept.name.clone()).collect();
            (entries, left)
        }
    }

    #[test]
    fn a_held_csharp_stream_client_becomes_a_stream_entry_and_leaves_the_event_types() {
        let held = format!(
            "{}[Service]\npublic sealed class ProbeService {{\n    [Needs]\n    private readonly TicksClient _ticks;\n    [OnEvent]\n    public void Heard(Tick tick) {{}}\n}}\n",
            Samples::CLIENT
        );
        let (entries, left) = Samples::taken(&held, "ProbeService", true);
        assert_eq!(left, ["ProbeService"]);
        assert_eq!(
            entries,
            "[\"__stream_TicksClient_Receive\"] = TacMember.ClientStream(\"{\\\"client\\\":\\\"TicksClient\\\",\\\"event\\\":\\\"Tick\\\",\\\"models\\\":null,\\\"path\\\":\\\"/ticks\\\",\\\"socket\\\":false}\"),\n"
        );
        let unheld = format!(
            "{}[Service]\npublic sealed class QuietService {{\n    public int Count = 0;\n}}\n",
            Samples::CLIENT
        );
        let (entries, left) = Samples::taken(&unheld, "QuietService", true);
        assert!(entries.is_empty(), "{entries}");
        assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn a_natively_linked_csharp_service_hands_its_stream_client_to_the_page() {
        let source = format!(
            "{}[Service]\npublic sealed class ProbeService {{\n    [Needs]\n    private readonly TicksClient _ticks;\n    [OnEvent]\n    public void Heard(Tick tick) {{}}\n}}\n",
            Samples::CLIENT
        );
        let (entries, left) = Samples::taken(&source, "ProbeService", false);
        assert_eq!(left, ["ProbeService"]);
        assert!(
            entries.starts_with("[\"__stream_TicksClient_Receive\"] = TacMember.ClientStream("),
            "{entries}"
        );
    }

    #[test]
    fn an_fsharp_service_hands_its_stream_client_to_the_page() {
        let source = format!(
            "{}[Service]\npublic sealed class ProbeService {{\n    public TicksClient Ticks;\n}}\n",
            Samples::CLIENT
        );
        let path = Path::new(Samples::PATH);
        let mut module = crate::events::extract(path, &source, "tac")
            .expect("events")
            .expect("module");
        let service = super::super::held_service::HeldService {
            class: "ProbeService",
            language: CsharpStreamClients::FSHARP,
            path,
        };
        let entries = CsharpStreamClients::held_entries(
            &mut module,
            &[String::from("TicksClient")],
            &service,
        )
        .expect("entries");
        assert!(
            entries.starts_with("[\"__stream_TicksClient_Receive\"] = TacMember.ClientStream("),
            "{entries}"
        );
    }
}
