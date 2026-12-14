import java.lang.foreign.Arena;
import java.lang.foreign.MemoryLayout;
import java.lang.foreign.MemorySegment;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import static java.lang.foreign.ValueLayout.JAVA_BYTE;

public class HttpArenaBuffersProbe {
    public static void main(String[] args) throws Exception {
        var client = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build();
        var uri = URI.create("http://127.0.0.1:" + args[0] + "/body");
        var handler = HttpResponse.BodyHandlers.ofString(StandardCharsets.UTF_8);
        ByteBuffer view;
        try (Arena arena = Arena.ofShared()) {
            MemorySegment text = arena.allocateFrom("#café\r\nline2#");
            MemorySegment segment = text.asSlice(0, text.byteSize() - 1);
            view = segment.asByteBuffer().asReadOnlyBuffer();
            view.position(1).limit(view.capacity() - 1);
            HttpMappedBuffersProbe.receive(view);
            var publisher = HttpMappedBuffersProbe.publisher(view);
            var request = HttpRequest.newBuilder(uri).POST(publisher).build();
            System.out.println(client.send(request, handler).body());
            segment.set(JAVA_BYTE, 1, (byte)'C');
            System.out.println(client.sendAsync(request, handler).join().body());
            System.out.println(view.position() + " " + view.remaining());

            ByteBuffer requestView;
            try (Arena requestScope = Arena.ofShared()) {
                var data = MemorySegment.ofAddress(segment.address() + 1).reinterpret(
                        segment.byteSize() - 2, requestScope,
                        bytes -> System.out.println("released " + bytes.get(JAVA_BYTE, 0)));
                requestView = data.asReadOnly().asByteBuffer();
                var next = HttpRequest.newBuilder(uri)
                        .POST(HttpMappedBuffersProbe.publisher(requestView)).build();
                segment.set(JAVA_BYTE, 1, (byte)'K');
                System.out.println(client.sendAsync(next, handler).join().body());

                // The first boundary splits the UTF-8 encoding of é.
                ByteBuffer[] chunks = data.asReadOnly().elements(MemoryLayout.sequenceLayout(4, JAVA_BYTE))
                        .map(MemorySegment::asByteBuffer).toArray(ByteBuffer[]::new);
                var chunked = HttpRequest.newBuilder(uri)
                        .POST(HttpMappedBuffersProbe.publisher(chunks)).build();
                segment.set(JAVA_BYTE, 1, (byte)'M');
                System.out.println(client.sendAsync(chunked, handler).join().body());
                System.out.println(chunks.length + " " + chunks[0].remaining() + " " + chunks[2].isReadOnly());
            }
            try {
                requestView.get(0);
                throw new AssertionError();
            } catch (IllegalStateException expected) {
                System.out.println("request closed " + view.get(1));
            }
        }
        try {
            view.get();
            throw new AssertionError();
        } catch (IllegalStateException expected) {
            System.out.println("closed");
        }
    }
}
