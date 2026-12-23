# javawc patch to h2

The source is the MIT-licensed h2 0.4.21 Cargo release, published from
upstream commit ea0a5d529280a74f133f9b2ab7ca689f2e378820.
It includes [upstream changes to src/ through 39a3c7c3](https://github.com/hyperium/h2/compare/ea0a5d529280a74f133f9b2ab7ca689f2e378820...39a3c7c3fc511db2a402f9c93a4b1877c3cf8933)
for DATA accounting after reset (#1016), initial header map capacity (#1019),
header validation across CONTINUATION frames (#1020), pending streams on
GOAWAY (#1037) and limits on buffered informational responses (#1038).

The patch adds SendRequest::adopt_upgrade_stream to attach a response future
to stream 1 after an HTTP/1.1 request has upgraded the connection to h2c.
It records the initial stream as locally half-closed without sending a second
request. HPACK, flow control, and the other stream transitions use the
existing h2 implementation.

Server-side requests carry their `h2::StreamId` in the request extensions.
This lets the Servlet host read the ID after Hyper wraps the receive stream.

The Java HttpClient uses `Builder::inclusive_max_header_list_size` to
advertise the configured byte limit and accept a block exactly at the
limit. The decoder's exclusive threshold is one byte higher, both before
and after the peer acknowledges SETTINGS. The ordinary builder retains
its existing behavior. `ResponseFuture::oversized_header_list_size` exposes
the decoded size at the first field over the limit, scoped to that stream,
so the host can construct Java's protocol exception without retaining
discarded header values. The decoder retains that first size across
CONTINUATION frames along with the upstream per-block validation state.
