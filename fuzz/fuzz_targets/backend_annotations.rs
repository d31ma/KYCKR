#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((&language, source)) = data.split_first() else {
        return;
    };
    let Ok(source) = std::str::from_utf8(source) else {
        return;
    };
    let extensions = ["js", "ts", "py", "php", "java", "kt", "cs", "rs"];
    let extension = extensions[usize::from(language) % extensions.len()];
    let _ = kyckr::fuzzing::compile_backend_annotations(source, extension);
});
