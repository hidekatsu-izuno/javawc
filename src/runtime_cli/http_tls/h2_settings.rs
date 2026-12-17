//! HTTP/2 receive limits advertised by archive HTTP clients.

use h2::client::Builder;

#[derive(Clone, Copy)]
pub(in crate::runtime_cli) struct ReceiveSettings {
    pub idle_timeout: Option<std::time::Duration>,
    pub header_table_size: u32,
    pub enable_push: bool,
    pub max_streams: u32,
    pub stream_window: u32,
    pub connection_window: u32,
    pub frame_size: u32,
}

impl ReceiveSettings {
    pub(in crate::runtime_cli) fn apply(self, builder: &mut Builder) {
        builder
            .header_table_size(self.header_table_size)
            .max_concurrent_streams(self.max_streams)
            .initial_window_size(self.stream_window)
            .initial_connection_window_size(self.connection_window)
            .max_frame_size(self.frame_size);
    }
}
