import jakarta.servlet.ReadListener;
import jakarta.servlet.ServletInputStream;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;

@WebServlet(urlPatterns = {"/buffer", "/readonly", "/empty", "/closed", "/line", "/wrapped", "/async"},
        asyncSupported = true)
public class ServletInputBufferProbe extends HttpServlet {
    @FunctionalInterface
    private interface InputOperation {
        int invoke() throws IOException;
    }

    private static String outcome(InputOperation operation) {
        try {
            return Integer.toString(operation.invoke());
        } catch (IOException | RuntimeException failure) {
            return failure.getClass().getSimpleName();
        }
    }

    @Override
    protected void doPost(HttpServletRequest request, HttpServletResponse response) throws IOException {
        var input = request.getInputStream();
        var writer = response.getWriter();
        switch (request.getServletPath()) {
            case "/buffer":
                var outer = ByteBuffer.allocateDirect(10);
                outer.position(2).limit(8);
                var slice = outer.slice();
                slice.position(1).mark();
                int n = input.read(slice);
                writer.println(n + ":" + slice.position() + ":" + slice.limit() + ":" + slice.reset().position()
                        + ":" + outer.get(3) + ":" + outer.get(7) + ":" + input.read());
                return;
            case "/readonly":
                writer.println(outcome(() -> input.read(ByteBuffer.allocate(3).asReadOnlyBuffer()))
                        + ":" + new String(input.readAllBytes(), StandardCharsets.US_ASCII));
                return;
            case "/empty":
                writer.println(input.read(ByteBuffer.allocate(0)) + ":"
                        + outcome(() -> input.read(ByteBuffer.allocate(3).asReadOnlyBuffer())));
                return;
            case "/closed":
                input.close();
                writer.println(outcome(() -> input.read(ByteBuffer.allocate(0))) + ":"
                        + outcome(() -> input.read(ByteBuffer.allocate(3).asReadOnlyBuffer())) + ":"
                        + outcome(() -> input.read((ByteBuffer) null)));
                return;
            case "/line":
                byte[] bytes = new byte[6];
                writer.println(line(input, bytes, 2, 4) + ":" + line(input, bytes, 1, 2) + ":"
                        + line(input, bytes, 1, 4) + ":" + line(input, bytes, 1, 4) + ":"
                        + line(input, bytes, 1, 4) + ":" + input.readLine(null, -1, 0));
                return;
            case "/wrapped":
                var wrapper = new AppStream();
                var destination = ByteBuffer.allocate(4);
                destination.position(1);
                writer.println(wrapper.read(destination) + ":" + destination.position() + ":"
                        + destination.limit() + ":" + destination.get() + ":"
                        + outcome(() -> wrapper.read(ByteBuffer.allocate(2).asReadOnlyBuffer())) + ":"
                        + line(wrapper, new byte[5], 0, 5) + ":" + wrapper.events);
                return;
            default:
                var async = request.startAsync();
                var body = new ByteArrayOutputStream();
                var buffer = ByteBuffer.allocate(4);
                var before = new StringBuilder();
                var checkedReady = new boolean[1];
                input.setReadListener(new ReadListener() {
                    public void onDataAvailable() throws IOException {
                        while (input.isReady() && !input.isFinished()) {
                            if (!checkedReady[0]) {
                                before.append(':').append(outcome(() -> input.read(ByteBuffer.allocate(8).asReadOnlyBuffer())));
                                before.append(':').append(input.read(ByteBuffer.allocate(0)));
                                before.append(':').append(outcome(() -> input.readLine(null, 0, 0)));
                                checkedReady[0] = true;
                            }
                            buffer.clear().position(1);
                            int count = input.read(buffer);
                            if (count <= 0) return;
                            while (buffer.hasRemaining()) body.write(buffer.get());
                        }
                    }

                    public void onAllDataRead() {
                        writer.println(before + ":" + body.toString(StandardCharsets.US_ASCII));
                        async.complete();
                    }

                    public void onError(Throwable failure) {
                        response.setStatus(500);
                        writer.println(failure.getClass().getName());
                        async.complete();
                    }
                });
                before.append(input.isReady()).append(':');
                before.append(outcome(() -> input.read(ByteBuffer.allocate(0)))).append(':');
                before.append(outcome(() -> input.read(ByteBuffer.allocate(2).asReadOnlyBuffer())));
        }
    }

    private static String line(ServletInputStream input, byte[] bytes, int offset, int length)
            throws IOException {
        int count = input.readLine(bytes, offset, length);
        if (count < 0) return Integer.toString(count);
        return count + "/" + new String(bytes, offset, count, StandardCharsets.US_ASCII)
                .replace("\r", "R").replace("\n", "N");
    }

    private static final class AppStream extends ServletInputStream {
        private int single;
        final StringBuilder events = new StringBuilder();

        public boolean isFinished() { return false; }
        public boolean isReady() { return true; }
        public void setReadListener(ReadListener listener) { }

        public int read(byte[] bytes) {
            events.append("a");
            bytes[0] = 85;
            return 1;
        }

        public int read(byte[] bytes, int offset, int length) {
            events.append("r");
            bytes[offset] = 71;
            return 1;
        }

        public int read() {
            events.append("b");
            return single++ == 0 ? 75 : 10;
        }
    }
}
