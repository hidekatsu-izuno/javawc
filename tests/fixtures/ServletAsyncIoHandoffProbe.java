import java.io.IOException;
import java.nio.ByteBuffer;
import java.util.Arrays;
import jakarta.servlet.AsyncContext;
import jakarta.servlet.AsyncEvent;
import jakarta.servlet.AsyncListener;
import jakarta.servlet.DispatcherType;
import jakarta.servlet.ReadListener;
import jakarta.servlet.ServletInputStream;
import jakarta.servlet.ServletOutputStream;
import jakarta.servlet.WriteListener;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet(urlPatterns = {"/begin/*", "/target/*", "/trace"}, asyncSupported = true)
public final class ServletAsyncIoHandoffProbe extends HttpServlet {
    private volatile String trace = "";

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        response.getWriter().println(trace);
    }

    @Override
    protected void doPost(HttpServletRequest request, HttpServletResponse response) throws IOException {
        String path = request.getPathInfo();
        if (request.getDispatcherType() == DispatcherType.ASYNC) {
            target(path, request, response);
            return;
        }
        trace = "";
        AsyncContext context = start(request);
        if (path.startsWith("/read")) {
            ServletInputStream input = request.getInputStream();
            input.setReadListener(new Reading() {
                @Override
                public void onDataAvailable() throws IOException {
                    if (path.equals("/read-eof")) {
                        while (input.isReady() && !input.isFinished()) {
                            input.read();
                        }
                    } else {
                        record("first-read:" + input.read());
                        context.dispatch("/target" + path);
                    }
                }
                @Override
                public void onAllDataRead() {
                    record("first-end");
                    context.dispatch("/target" + path);
                }
            });
        } else {
            ServletOutputStream output = response.getOutputStream();
            byte[] payload = new byte[path.equals("/complete") ? 4 : 64 * 1024];
            Arrays.fill(payload, (byte) 'o');
            payload[payload.length - 1] = '|';
            ByteBuffer bytes = ByteBuffer.wrap(payload);
            request.setAttribute("buffer", bytes);
            output.setWriteListener(new Writing() {
                @Override
                public void onWritePossible() throws IOException {
                    record("first-write");
                    output.write(bytes);
                    if (path.equals("/complete")) {
                        context.complete();
                    } else {
                        context.dispatch("/target" + path);
                    }
                }
            });
        }
    }

    private void target(String path, HttpServletRequest request, HttpServletResponse response) throws IOException {
        if (path.equals("/read-blocking")) {
            ServletInputStream input = request.getInputStream();
            record("target-blocking:" + input.isReady());
            ServletOutputStream output = response.getOutputStream();
            response.flushBuffer();
            while (true) {
                int value = input.read();
                if (value == -1) {
                    break;
                }
                output.write(value);
            }
            return;
        }
        AsyncContext context = start(request);
        if (path.equals("/read-eof")) {
            context.setTimeout(120);
            ServletInputStream input = request.getInputStream();
            record("already-finished:" + input.isFinished());
            input.setReadListener(new Reading() {
                @Override
                public void onDataAvailable() {
                    record("duplicate-data");
                }

                @Override
                public void onAllDataRead() {
                    record("duplicate-end");
                    context.complete();
                }
            });
            response.getWriter().print("empty");
        } else if (path.equals("/read-restart")) {
            ServletInputStream input = request.getInputStream();
            StringBuilder body = new StringBuilder();
            try {
                input.setReadListener(new Reading() {
                    @Override
                    public void onDataAvailable() throws IOException {
                        while (input.isReady() && !input.isFinished()) {
                            int value = input.read();
                            if (value >= 0) {
                                body.append((char) value);
                            }
                        }
                    }
                    @Override
                    public void onAllDataRead() throws IOException {
                        record("second-read:" + body);
                        response.getWriter().write(body.toString());
                        context.complete();
                    }
                });
            } catch (IllegalStateException error) {
                record("read-registration-rejected");
                context.complete();
            }
        } else {
            ServletOutputStream output = response.getOutputStream();
            ByteBuffer bytes = (ByteBuffer) request.getAttribute("buffer");
            record("buffer-advanced:" + (bytes.position() == bytes.limit()));
            try {
                output.setWriteListener(new Writing() {
                    @Override
                    public void onWritePossible() throws IOException {
                        record("second-write");
                        output.print("new");
                        context.complete();
                    }
                });
            } catch (IllegalStateException error) {
                record("write-registration-rejected");
                context.complete();
            }
        }
    }

    private AsyncContext start(HttpServletRequest request) {
        AsyncContext context = request.startAsync();
        context.setTimeout(3000);
        context.addListener(new AsyncListener() {
            @Override
            public void onComplete(AsyncEvent event) {
                record("done");
            }

            @Override
            public void onError(AsyncEvent event) {
                record("async-error");
            }

            @Override
            public void onTimeout(AsyncEvent event) {
                record("timeout");
                event.getAsyncContext().complete();
            }
            @Override
            public void onStartAsync(AsyncEvent event) {
                record("restart");
            }
        });
        return context;
    }

    private void record(String event) {
        trace += event + ";";
    }

    private abstract class Reading implements ReadListener {
        @Override
        public void onError(Throwable failure) {
            record("read-error");
        }
    }

    private abstract class Writing implements WriteListener {
        @Override
        public void onError(Throwable failure) {
            record("write-error");
        }
    }
}
