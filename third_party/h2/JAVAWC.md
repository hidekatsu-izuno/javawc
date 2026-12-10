# javawc patch to h2

The source is the MIT-licensed h2 0.4.21 Cargo release, published from
upstream commit ea0a5d529280a74f133f9b2ab7ca689f2e378820.

The patch adds SendRequest::adopt_upgrade_stream to attach a response future
to stream 1 after an HTTP/1.1 request has upgraded the connection to h2c.
It records the initial stream as locally half-closed without sending a second
request. HPACK, flow control, and the other stream transitions use the
existing h2 implementation.

Server-side requests carry their `h2::StreamId` in the request extensions.
This lets the Servlet host read the ID after Hyper wraps the receive stream.
