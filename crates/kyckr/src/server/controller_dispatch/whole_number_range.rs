use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct WholeNumberRange {
    least: i128,
    most: i128,
}

impl WholeNumberRange {
    const PLAIN_NAME: &'static str = "a whole number";
    const CONSTANT_PREFIX: &'static str = "const ";
    const TYPE_BREAKS: [char; 12] = ['<', '>', '[', ']', '(', ')', '*', '&', '?', ':', ',', '\''];
    const FSHARP: &'static str = "fs";

    const SIGNED_8: Self = Self::signed(8);
    const SIGNED_16: Self = Self::signed(16);
    const SIGNED_32: Self = Self::signed(32);
    const SIGNED_64: Self = Self::signed(64);
    const UNSIGNED_8: Self = Self::unsigned(8);
    const UNSIGNED_16: Self = Self::unsigned(16);
    const UNSIGNED_32: Self = Self::unsigned(32);
    const UNSIGNED_64: Self = Self::unsigned(64);

    const GO: &'static [(&'static str, Self)] = &[
        ("int", Self::SIGNED_64),
        ("int8", Self::SIGNED_8),
        ("int16", Self::SIGNED_16),
        ("int32", Self::SIGNED_32),
        ("int64", Self::SIGNED_64),
        ("uint", Self::UNSIGNED_64),
        ("uint8", Self::UNSIGNED_8),
        ("uint16", Self::UNSIGNED_16),
        ("uint32", Self::UNSIGNED_32),
        ("uint64", Self::UNSIGNED_64),
    ];
    const RUST: &'static [(&'static str, Self)] = &[
        ("i8", Self::SIGNED_8),
        ("i16", Self::SIGNED_16),
        ("i32", Self::SIGNED_32),
        ("i64", Self::SIGNED_64),
        ("isize", Self::SIGNED_64),
        ("u8", Self::UNSIGNED_8),
        ("u16", Self::UNSIGNED_16),
        ("u32", Self::UNSIGNED_32),
        ("u64", Self::UNSIGNED_64),
        ("u128", Self::UNSIGNED_64),
        ("usize", Self::UNSIGNED_64),
    ];
    const DOTNET: &'static [(&'static str, Self)] = &[
        ("sbyte", Self::SIGNED_8),
        ("short", Self::SIGNED_16),
        ("int16", Self::SIGNED_16),
        ("Int16", Self::SIGNED_16),
        ("int", Self::SIGNED_32),
        ("int32", Self::SIGNED_32),
        ("Int32", Self::SIGNED_32),
        ("long", Self::SIGNED_64),
        ("int64", Self::SIGNED_64),
        ("Int64", Self::SIGNED_64),
        ("byte", Self::UNSIGNED_8),
        ("ushort", Self::UNSIGNED_16),
        ("uint16", Self::UNSIGNED_16),
        ("uint", Self::UNSIGNED_32),
        ("uint32", Self::UNSIGNED_32),
        ("ulong", Self::UNSIGNED_64),
        ("uint64", Self::UNSIGNED_64),
    ];
    const JVM: &'static [(&'static str, Self)] = &[
        ("byte", Self::SIGNED_8),
        ("Byte", Self::SIGNED_8),
        ("short", Self::SIGNED_16),
        ("Short", Self::SIGNED_16),
        ("int", Self::SIGNED_32),
        ("Int", Self::SIGNED_32),
        ("Integer", Self::SIGNED_32),
        ("long", Self::SIGNED_64),
        ("Long", Self::SIGNED_64),
    ];
    const CPP: &'static [(&'static str, Self)] = &[
        ("int8_t", Self::SIGNED_8),
        ("short", Self::SIGNED_16),
        ("int16_t", Self::SIGNED_16),
        ("int", Self::SIGNED_32),
        ("int32_t", Self::SIGNED_32),
        ("long long", Self::SIGNED_64),
        ("int64_t", Self::SIGNED_64),
        ("uint8_t", Self::UNSIGNED_8),
        ("unsigned short", Self::UNSIGNED_16),
        ("uint16_t", Self::UNSIGNED_16),
        ("unsigned", Self::UNSIGNED_32),
        ("unsigned int", Self::UNSIGNED_32),
        ("uint32_t", Self::UNSIGNED_32),
        ("unsigned long long", Self::UNSIGNED_64),
        ("uint64_t", Self::UNSIGNED_64),
        ("size_t", Self::UNSIGNED_64),
    ];

    const fn signed(bits: u32) -> Self {
        let most = (1_i128 << (bits - 1)) - 1;
        Self {
            least: -most - 1,
            most,
        }
    }

    const fn unsigned(bits: u32) -> Self {
        Self {
            least: 0,
            most: (1_i128 << bits) - 1,
        }
    }

    pub(super) fn of(extension: &str, type_text: &str) -> Option<Self> {
        let name = Self::innermost_name(extension, type_text);
        Self::names(extension)
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, range)| *range)
    }

    fn names(extension: &str) -> &'static [(&'static str, Self)] {
        match extension {
            "go" => Self::GO,
            "rs" => Self::RUST,
            "cs" | "fs" => Self::DOTNET,
            "java" | "groovy" | "kt" => Self::JVM,
            "cpp" | "hpp" => Self::CPP,
            _ => &[],
        }
    }

    fn innermost_name<'a>(extension: &str, type_text: &'a str) -> &'a str {
        let last = type_text
            .split(Self::TYPE_BREAKS)
            .map(str::trim)
            .rfind(|part| !part.is_empty())
            .unwrap_or_default()
            .trim_start_matches(Self::CONSTANT_PREFIX);
        Self::without_fsharp_wrapper(extension, last)
    }

    fn without_fsharp_wrapper<'a>(extension: &str, name: &'a str) -> &'a str {
        if extension == Self::FSHARP {
            return name.split_whitespace().next().unwrap_or_default();
        }
        name
    }

    pub(super) fn read(self, text: &str) -> Result<Value, String> {
        let number = text
            .parse::<i128>()
            .map_err(|_| String::from(Self::PLAIN_NAME))?;
        self.value(number).ok_or_else(|| self.description())
    }

    fn value(self, number: i128) -> Option<Value> {
        let fits = (self.least..=self.most).contains(&number);
        fits.then(|| Self::json(number)).flatten()
    }

    fn json(number: i128) -> Option<Value> {
        i64::try_from(number)
            .map(Value::from)
            .or_else(|_| u64::try_from(number).map(Value::from))
            .ok()
    }

    fn description(self) -> String {
        format!("{} from {} to {}", Self::PLAIN_NAME, self.least, self.most)
    }
}

#[cfg(test)]
mod tests {
    use super::WholeNumberRange;
    use serde_json::json;

    #[test]
    fn a_range_follows_the_type_name_of_each_language() {
        for (extension, type_text, least, most) in [
            ("go", "uint64", 0, i128::from(u64::MAX)),
            ("go", "*uint8", 0, 255),
            ("go", "[]uint16", 0, 65_535),
            ("go", "int", i128::from(i64::MIN), i128::from(i64::MAX)),
            ("rs", "Option<u32>", 0, i128::from(u32::MAX)),
            ("rs", "Vec<i8>", -128, 127),
            ("cs", "uint?", 0, i128::from(u32::MAX)),
            ("cs", "List<byte>", 0, 255),
            ("fs", "uint16 option", 0, 65_535),
            ("java", "byte", -128, 127),
            ("kt", "List<Short>?", -32_768, 32_767),
            ("cpp", "std::optional<std::uint8_t>", 0, 255),
            ("cpp", "const unsigned int&", 0, i128::from(u32::MAX)),
        ] {
            assert_eq!(
                WholeNumberRange::of(extension, type_text),
                Some(WholeNumberRange { least, most }),
                "{extension} {type_text}"
            );
        }
    }

    #[test]
    fn a_type_without_a_width_has_no_range() {
        for (extension, type_text) in [
            ("ts", "number"),
            ("py", "int"),
            ("java", "BigInteger"),
            ("go", "string"),
            ("go", ""),
        ] {
            assert_eq!(WholeNumberRange::of(extension, type_text), None);
        }
    }

    #[test]
    fn a_text_is_read_only_inside_its_range() {
        let range = WholeNumberRange::UNSIGNED_8;
        assert_eq!(range.read("0"), Ok(json!(0)));
        assert_eq!(range.read("-0"), Ok(json!(0)));
        assert_eq!(range.read("255"), Ok(json!(255)));
        let refused = Err(String::from("a whole number from 0 to 255"));
        assert_eq!(range.read("-1"), refused);
        assert_eq!(range.read("256"), refused);
        for text in ["1.5", "-1.5", "five", ""] {
            assert_eq!(range.read(text), Err(String::from("a whole number")));
        }
    }

    #[test]
    fn the_widest_unsigned_number_keeps_every_digit() {
        let widest = u64::MAX.to_string();
        assert_eq!(
            WholeNumberRange::UNSIGNED_64.read(&widest),
            Ok(json!(u64::MAX))
        );
    }
}
