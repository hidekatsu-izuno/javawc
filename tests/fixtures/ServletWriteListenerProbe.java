import java.io.IOException;
import java.nio.ByteBuffer;
import java.util.Arrays;
import jakarta.servlet.AsyncContext;
import jakarta.servlet.AsyncEvent;
import jakarta.servlet.AsyncListener;
import jakarta.servlet.ServletOutputStream;
import jakarta.servlet.WriteListener;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet(urlPatterns = {"/stream", "/single", "/quick", "/stats", "/guard", "/callback-error"},
        asyncSupported = true)
public class ServletWriteListenerProbe extends HttpServlet {
    private static final int CHUNK = 32 * 1024;
    private static final int TOTAL = 24 * 1024 * 1024;
    private static volatile int callbacks;
    private static volatile boolean blocked;
    private static volatile boolean rejected;
    private static volatile boolean completed;
    private static volatile boolean bufferConsumed;
    private static volatile boolean failure;

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException {
        String path = request.getServletPath();
        if ("/quick".equals(path)) {
            response.getWriter().write("quick");
            return;
        }
        if ("/stats".equals(path)) {
            response.getWriter().write(callbacks + ":" + blocked + ":" + rejected
                    + ":" + completed + ":" + bufferConsumed + ":" + failure);
            return;
        }
        ServletOutputStream output = response.getOutputStream();
        if ("/guard".equals(path)) {
            try {
                output.setWriteListener(new Producer(null, output, false));
                output.print("accepted");
            } catch (IllegalStateException expected) {
                output.print("rejected");
            }
            return;
        }

        callbacks = 0;
        blocked = false;
        rejected = false;
        completed = false;
        bufferConsumed = false;
        failure = false;
        AsyncContext async = request.startAsync();
        async.setTimeout(4000);
        boolean single = "/single".equals(path);
        if (single) {
            response.setContentLength(TOTAL);
        }
        Producer producer = new Producer(async, output, single);
        async.addListener(producer);
        if ("/callback-error".equals(path)) {
            producer.problem = new IllegalArgumentException("producer failed");
        }
        output.setWriteListener(producer);
        try {
            output.setWriteListener(producer);
            response.setHeader("X-Duplicate", "accepted");
        } catch (IllegalStateException expected) {
            response.setHeader("X-Duplicate", "rejected");
        }
    }

    private static final class Producer implements WriteListener, AsyncListener {
        private final AsyncContext async;
        private final ServletOutputStream output;
        private final boolean single;
        private final byte[] bytes;
        private ByteBuffer pending;
        private int written;
        private RuntimeException problem;

        Producer(AsyncContext async, ServletOutputStream output, boolean single) {
            this.async = async;
            this.output = output;
            this.single = single;
            bytes = new byte[(single ? TOTAL : CHUNK) + 2];
            Arrays.fill(bytes, (byte) 'w');
            bytes[0] = 37;
            bytes[bytes.length - 1] = 37;
        }

        @Override
        public void onWritePossible() throws IOException {
            callbacks++;
            if (problem != null) {
                throw problem;
            }
            while (output.isReady()) {
                if (pending != null && pending.position() != pending.limit()) {
                    throw new IOException("ByteBuffer position did not advance");
                }
                if (written == TOTAL) {
                    output.close();
                    async.complete();
                    return;
                }
                int size = single ? TOTAL : CHUNK;
                pending = ByteBuffer.wrap(bytes, 1, size);
                output.write(pending);
                written += size;
                if (single) {
                    output.close();
                    async.complete();
                    return;
                }
            }
            blocked = true;
            try {
                output.flush();
            } catch (IllegalStateException expected) {
                rejected = true;
            }
        }

        @Override
        public void onError(Throwable error) {
            failure = problem == null ? error instanceof IOException : error == problem;
            async.complete();
        }

        @Override
        public void onComplete(AsyncEvent event) {
            bufferConsumed = pending != null && pending.position() == pending.limit();
            completed = true;
        }

        @Override
        public void onError(AsyncEvent event) {}

        @Override
        public void onTimeout(AsyncEvent event) {}

        @Override
        public void onStartAsync(AsyncEvent event) {}
    }
}
