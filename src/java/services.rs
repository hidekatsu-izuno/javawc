pub(crate) const CONFIGURATIONS: &str = "META-INF/services/";

pub(crate) fn configuration_lines(text: &str) -> impl Iterator<Item = &str> {
    text.split_terminator('\n')
        .flat_map(|line| line.strip_suffix('\r').unwrap_or(line).split('\r'))
        .map(|line| {
            let name = line.split_once('#').map_or(line, |(name, _)| name);
            name.trim_matches(|character: char| character <= ' ')
        })
}
