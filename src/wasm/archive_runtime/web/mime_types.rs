//! Additional formats commonly served by web applications. These defaults
//! never change URLConnection's FileNameMap or override a JDK mapping.
pub(super) fn web_fallback(extension: &str) -> Option<&'static str> {
    // Media types follow https://www.iana.org/assignments/media-types/
    Some(match extension {
        // Web assets and feeds
        "css" => "text/css",
        "js" | "mjs" => "text/javascript",
        "json" | "map" => "application/json",
        "webmanifest" => "application/manifest+json",
        "wasm" => "application/wasm",
        "xhtml" => "application/xhtml+xml",
        "rss" => "application/rss+xml",
        "atom" => "application/atom+xml",

        // Documents and structured data
        "md" | "markdown" | "mdown" | "mkd" | "mkdn" => "text/markdown",
        "org" => "text/org",
        "epub" => "application/epub+zip",
        "ics" | "ifb" => "text/calendar",
        "vcf" | "vcard" => "text/vcard",
        "csv" => "text/csv",
        "yaml" | "yml" => "application/yaml",
        "toml" => "application/toml",
        "jsonld" => "application/ld+json",
        "geojson" => "application/geo+json",
        "cbor" => "application/cbor",
        "parquet" => "application/vnd.apache.parquet",
        "sqlite" | "sqlite3" => "application/vnd.sqlite3",
        "sql" => "application/sql",
        "zst" => "application/zstd",

        // Images, models and fonts
        "svg" | "svgz" => "image/svg+xml",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "apng" => "image/apng",
        "jxl" => "image/jxl",
        "heic" => "image/heic",
        "heif" => "image/heif",
        "gltf" => "model/gltf+json",
        "glb" => "model/gltf-binary",
        "ico" => "image/vnd.microsoft.icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "ttc" | "otc" => "font/collection",

        // Media and streaming
        "vtt" => "text/vtt",
        "aac" => "audio/aac",
        "flac" => "audio/flac",
        "weba" => "audio/webm",
        "mid" | "midi" => "audio/midi",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "ogv" => "video/ogg",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "m3u8" => "application/vnd.apple.mpegurl",
        "mpd" => "application/dash+xml",
        _ => return None,
    })
}
