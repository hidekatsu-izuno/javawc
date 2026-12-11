import java.io.IOException;

import jakarta.servlet.AsyncContext;
import jakarta.servlet.AsyncEvent;
import jakarta.servlet.AsyncListener;
import jakarta.servlet.RequestDispatcher;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet(urlPatterns = {"/preserve", "/replace", "/dispatch", "/report", "/resume", "/trace"},
        asyncSupported = true)
public final class ServletAsyncErrorCauseProbe extends HttpServlet {
    private static final String ERROR = RequestDispatcher.ERROR_EXCEPTION;
    private static final String ORIGINAL = "probe.original";
    private static final String REPLACEMENT = "probe.replacement";
    private static volatile String trace = "";

    @Override
    protected void service(HttpServletRequest request, HttpServletResponse response)
            throws IOException {
        switch (request.getServletPath()) {
        case "/trace":
            response.getWriter().write(trace);
            return;
        case "/report":
            trace += "page:" + (request.getAttribute(ERROR) == request.getAttribute(ORIGINAL)) + ";";
            Object replacement = request.getAttribute(REPLACEMENT);
            if (replacement != null) {
                request.setAttribute(ERROR, replacement);
            }
            response.getWriter().write("report");
            return;
        case "/resume":
            trace += "dispatch:" + request.getDispatcherType() + ":"
                    + (request.getAttribute(ERROR) == request.getAttribute(ORIGINAL)) + ";";
            return;
        default:
            trace = "";
        }

        IllegalStateException original = new IllegalStateException("initial dispatch");
        Throwable replacement = request.getServletPath().equals("/replace")
                ? new IllegalArgumentException("error page") : null;
        request.setAttribute(ORIGINAL, original);
        request.setAttribute(REPLACEMENT, replacement);
        HttpServletRequestWrapper wrapper = new HttpServletRequestWrapper(request);
        AsyncContext async = request.startAsync(wrapper, response);
        async.setTimeout(2_000);
        Throwable expected = replacement == null ? original : replacement;
        boolean redispatch = request.getServletPath().equals("/dispatch");
        async.addListener(new Observer(expected, false, redispatch), wrapper, response);
        async.addListener(new Observer(expected, true, redispatch), wrapper, response);
        throw original;
    }

    private static final class Observer implements AsyncListener {
        private final Throwable expected;
        private final boolean second;
        private final boolean redispatch;

        Observer(Throwable expected, boolean second, boolean redispatch) {
            this.expected = expected;
            this.second = second;
            this.redispatch = redispatch;
        }

        @Override
        public void onError(AsyncEvent event) {
            Object attribute = event.getSuppliedRequest().getAttribute(ERROR);
            trace += (second ? "second:" : "first:") + (event.getThrowable() == expected)
                    + ":" + (attribute == (second && !redispatch ? null : expected)) + ";";
            if (second && redispatch) {
                event.getAsyncContext().dispatch("/resume");
            } else if (second) {
                event.getAsyncContext().complete();
            } else if (!redispatch) {
                event.getSuppliedRequest().removeAttribute(ERROR);
            }
        }

        @Override
        public void onComplete(AsyncEvent event) {
            if (second) {
                trace += "complete:" + (event.getThrowable() == null) + ":"
                        + (event.getSuppliedRequest().getAttribute(ERROR)
                                == (redispatch ? expected : null)) + ";";
            }
        }

        @Override
        public void onTimeout(AsyncEvent event) {
            trace += "timeout;";
            event.getAsyncContext().complete();
        }

        @Override
        public void onStartAsync(AsyncEvent event) {}
    }
}
