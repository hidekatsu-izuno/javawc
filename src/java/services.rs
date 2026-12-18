use super::identifier::identifier_flags;

pub(crate) const CONFIGURATIONS: &str = "META-INF/services/";

pub(crate) fn configuration_lines(text: &str) -> impl Iterator<Item = &str> {
    text.split_terminator('\n')
        .flat_map(|line| line.strip_suffix('\r').unwrap_or(line).split('\r'))
        .map(|line| {
            let name = line.split_once('#').map_or(line, |(name, _)| name);
            name.trim_matches(|character: char| character <= ' ')
        })
}

/// Validate a nonempty, trimmed service configuration entry for a target JDK.
pub fn provider_name_error(name: &str, release: i32) -> Option<String> {
    if name.contains([' ', '\t']) {
        Some("Illegal configuration-file syntax".into())
    } else {
        let mut chars = name.chars();
        (!(chars
            .next()
            .is_some_and(|ch| identifier_flags(ch as i32, release) & 1 != 0)
            && chars.all(|ch| ch == '.' || identifier_flags(ch as i32, release) & 2 != 0)))
        .then(|| format!("Illegal provider-class name: {name}"))
    }
}
