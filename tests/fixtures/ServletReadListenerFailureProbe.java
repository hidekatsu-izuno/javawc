import jakarta.servlet.AsyncContext;
import jakarta.servlet.AsyncEvent;
import jakarta.servlet.AsyncListener;
import jakarta.servlet.DispatcherType;
import jakarta.servlet.ReadListener;
import jakarta.servlet.RequestDispatcher;
import jakarta.servlet.ServletInputStream;
import jakarta.servlet.ServletRequest;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.util.Collections;

@WebServlet(urlPatterns = {
        "/trace", "/normal", "/data", "/end", "/read-handled", "/unhandled", "/recover", "/recovery-target",
        "/committed", "/replace-error"
}, asyncSupported = true)
public final class ServletReadListenerFailureProbe extends HttpServlet {
    private static final String EXPECTED = "expected.failure";
    private static volatile String trace = "";

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        response.getWriter().write(trace);
    }

    @Override
    protected void doPost(HttpServletRequest request, HttpServletResponse response) throws IOException {
        if (request.getDispatcherType() == DispatcherType.ASYNC) {
            trace += "recovered:" + request.getParameter("kind") + ":" + attribute(request) + ";";
            response.setStatus(202);
            response.getWriter().write("recovered");
            return;
        }
        trace = "";
        String path = request.getServletPath();
        AsyncContext context = request.startAsync();
        context.setTimeout(2400);
        ServletInputStream stream = request.getInputStream();
        Probe probe = new Probe(path, request, stream, context, response);
        request.setAttribute(EXPECTED, probe.expected());
        context.addListener(probe);
        if (path.equals("/replace-error")) {
            context.addListener(new VerifyReplacement());
        }
        stream.setReadListener(probe);
    }

    private static String attribute(ServletRequest request) {
        String name = RequestDispatcher.ERROR_EXCEPTION;
        Object value = request.getAttribute(name);
        if (value == null) {
            return "absent";
        }
        return (value == request.getAttribute(EXPECTED) ? "same" : "different")
                + ":" + Collections.list(request.getAttributeNames()).contains(name);
    }

    private static final class Probe implements ReadListener, AsyncListener {
        private final String path;
        private final HttpServletRequest request;
        private final ServletInputStream stream;
        private final AsyncContext context;
        private final HttpServletResponse response;
        private final IllegalArgumentException dataFailure = new IllegalArgumentException("read available");
        private final IOException endFailure = new IOException("read end");
        private int bytes;
        private boolean available;

        Probe(String path, HttpServletRequest request, ServletInputStream stream, AsyncContext context,
                HttpServletResponse response) {
            this.path = path;
            this.request = request;
            this.stream = stream;
            this.context = context;
            this.response = response;
        }

        @Override
        public void onDataAvailable() throws IOException {
            if (!available) {
                trace += "data;";
                available = true;
            }
            if (path.equals("/committed")) {
                response.getOutputStream().write('x');
                response.flushBuffer();
                trace += "committed:" + response.isCommitted() + ";";
            }
            if (!path.equals("/normal") && !path.equals("/end")) {
                throw dataFailure;
            }
            while (stream.isReady() && !stream.isFinished()) {
                if (stream.read() >= 0) {
                    bytes++;
                }
            }
        }

        @Override
        public void onAllDataRead() throws IOException {
            trace += "end:" + bytes + ";";
            if (path.equals("/end")) {
                throw endFailure;
            }
            response.getWriter().write("ok");
            context.complete();
        }

        @Override
        public void onError(Throwable failure) {
            trace += "read-error:" + (failure == expected()) + ":" + attribute(request) + ";";
            if (path.equals("/read-handled")) {
                context.complete();
            }
        }

        @Override
        public void onError(AsyncEvent event) {
            trace += "async-error:" + (event.getThrowable() == expected()) + ":"
                    + (event.getAsyncContext() == context) + ":" + attribute(event.getSuppliedRequest()) + ";";
            if (path.equals("/recover")) {
                event.getAsyncContext().dispatch("/recovery-target?kind=read");
            } else if (path.equals("/replace-error")) {
                event.getSuppliedRequest().setAttribute(RequestDispatcher.ERROR_EXCEPTION,
                        new IllegalStateException("application replacement"));
            } else if (!path.equals("/unhandled") && !path.equals("/read-handled")) {
                event.getAsyncContext().complete();
            }
        }

        @Override
        public void onComplete(AsyncEvent event) {
            trace += "complete:" + (event.getThrowable() == null) + ":"
                    + attribute(event.getSuppliedRequest()) + ";";
        }

        @Override
        public void onTimeout(AsyncEvent event) {
            trace += "timeout;";
            event.getAsyncContext().complete();
        }

        @Override
        public void onStartAsync(AsyncEvent event) {
            trace += "restart;";
        }

        private Throwable expected() {
            return path.equals("/end") ? endFailure : dataFailure;
        }
    }

    private static final class VerifyReplacement implements AsyncListener {
        @Override
        public void onError(AsyncEvent event) {
            ServletRequest request = event.getSuppliedRequest();
            trace += "replaced:" + attribute(request) + ":"
                    + (event.getThrowable() == request.getAttribute(EXPECTED)) + ";";
            event.getAsyncContext().dispatch("/recovery-target?kind=replaced");
        }

        @Override
        public void onComplete(AsyncEvent event) {}

        @Override
        public void onTimeout(AsyncEvent event) {}

        @Override
        public void onStartAsync(AsyncEvent event) {}
    }
}
