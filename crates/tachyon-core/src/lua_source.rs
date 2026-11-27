mod lua_behavior_edits;
mod lua_events;
mod lua_fields;
mod lua_input;
mod lua_lowering;
mod lua_resources;
mod lua_sockets;
mod lua_style;
mod lua_test_unit;
mod lua_view;
mod lua_yon;

#[cfg(test)]
mod lua_program;
#[cfg(test)]
mod runtime_tests;
#[cfg(test)]
mod tests;

pub(crate) use lua_behavior_edits::LuaBehaviorEdits;
use lua_events::LuaEvents;
pub(crate) use lua_fields::LuaFields;
use lua_input::LuaInput;
use lua_lowering::LuaLowering;
#[cfg(test)]
pub(crate) use lua_program::LuaProgram;
use lua_resources::LuaResources;
use lua_sockets::LuaSockets;
pub(crate) use lua_style::LuaStyle;
pub(crate) use lua_test_unit::LuaTestUnit;
pub(crate) use lua_view::LuaView;
pub(crate) use lua_yon::LuaYon;
use yckr_core::lua_body_sanitizer::LuaBodySanitizer;
pub(crate) use yckr_core::lua_lexer::LuaLexer;
use yckr_core::lua_line::LuaLine;
pub(crate) use yckr_core::lua_models::LuaModels;
pub(crate) use yckr_core::lua_shadow::LuaShadow;
use yckr_core::lua_shadow_writer::ShadowWriter;
use yckr_core::lua_types::LuaTypes;
use yckr_core::lua_writer_mode::WriterMode;
use yckr_core::shadow_lines::ShadowLines;

use std::path::Path;

pub(crate) struct LuaSource;

impl LuaSource {
    pub(crate) const EXTENSION: &'static str = "lua";
    pub(crate) const RUNTIME: &'static str = "lua";
    const SYNTAX: &'static str = "rb";

    pub(crate) fn is_lua(source: &Path) -> bool {
        source.extension().is_some_and(|extension| {
            extension.eq_ignore_ascii_case(yckr_core::lua_syntax::EXTENSION)
        })
    }

    pub(crate) fn syntax(extension: &str) -> &str {
        Self::syntax_of(extension)
    }

    pub(crate) fn long_string(text: &str) -> String {
        let equals = "=".repeat(Self::closing_level(text));
        format!("[{equals}[{text}]{equals}]")
    }

    fn closing_level(text: &str) -> usize {
        let probe = format!("{text}]");
        (0..=text.len())
            .find(|level| !probe.contains(&format!("]{}]", "=".repeat(*level))))
            .unwrap_or_default()
    }

    fn syntax_of(extension: &str) -> &str {
        if extension == yckr_core::lua_syntax::EXTENSION {
            return "rb";
        }
        extension
    }
}
