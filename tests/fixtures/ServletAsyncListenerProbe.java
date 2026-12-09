import java.io.IOException;
import jakarta.servlet.AsyncContext;
import jakarta.servlet.AsyncEvent;
import jakarta.servlet.AsyncListener;
import jakarta.servlet.ServletException;
import jakarta.servlet.ServletRequest;
import jakarta.servlet.ServletResponse;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletMapping;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.HttpServletResponseWrapper;

@WebServlet(urlPatterns = {
        "/trace", "/complete", "/restart", "/again", "/timeout", "/timeout-dispatch", "/recovered",
        "/error", "/unhandled", "/dispatch-error", "/task-error", "/throw", "/error-page"
}, asyncSupported = true)
public class ServletAsyncListenerProbe extends HttpServlet {
    private static volatile String trace = "";

    private static void record(String event) {
        trace += event + ";";
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        switch (request.getServletPath()) {
        case "/trace":
            response.getWriter().write(trace);
            return;
        case "/again":
            var mapping = (HttpServletMapping) request.getAttribute(AsyncContext.ASYNC_MAPPING);
            record("mapping:" + mapping.getPattern());
            AsyncContext restarted = request.startAsync();
            record("restarted");
            restarted.complete();
            response.getWriter().write("restarted");
            return;
        case "/recovered":
            record(request.getDispatcherType().name());
            response.getWriter().write("recovered");
            return;
        case "/throw":
            throw new IllegalArgumentException("redispatch");
        case "/error-page":
            var failure = (Throwable) request.getAttribute("jakarta.servlet.error.exception");
            record(request.getDispatcherType().name());
            response.getWriter().write(failure.getMessage());
            return;
        default:
            trace = "";
        }

        AsyncContext context = request.startAsync();
        Trace first = context.createListener(Trace.class);
        first.context = context;
        switch (request.getServletPath()) {
        case "/complete":
            first.name = "first";
            first.request = new HttpServletRequestWrapper(request);
            first.response = new HttpServletResponseWrapper(response);
            context.addListener(first, first.request, first.response);
            Trace second = new Trace();
            second.name = "second";
            second.context = context;
            second.request = request;
            second.response = response;
            context.addListener(second);
            AsyncEvent event = new AsyncEvent(context, new IllegalArgumentException("manual"));
            record("manual=" + (event.getSuppliedRequest() == request
                    && event.getSuppliedResponse() == response
                    && event.getThrowable().getMessage().equals("manual")));
            AsyncEvent supplied = new AsyncEvent(context, request, response, event.getThrowable());
            record("explicit=" + (supplied.getSuppliedRequest() == request
                    && supplied.getSuppliedResponse() == response
                    && supplied.getThrowable() == event.getThrowable()));
            try {
                context.createListener(NoDefaultConstructor.class);
                record("missing=false");
            } catch (ServletException expected) {
                record("missing=" + (expected.getCause() instanceof NoSuchMethodException));
            }
            response.getWriter().write("done");
            context.complete();
            record("started=" + request.isAsyncStarted());
            return;
        case "/restart":
            first.name = "retain";
            context.addListener(first);
            Trace discard = new Trace();
            discard.name = "discard";
            discard.context = context;
            context.addListener(discard);
            context.dispatch("/again");
            return;
        case "/timeout":
        case "/timeout-dispatch":
            first.name = request.getServletPath();
            context.addListener(first);
            context.setTimeout(120);
            return;
        case "/error":
        case "/unhandled":
            first.name = request.getServletPath();
            context.addListener(first);
            throw new IllegalArgumentException("initial");
        case "/dispatch-error":
            first.name = request.getServletPath();
            context.addListener(first);
            context.dispatch("/throw");
            return;
        case "/task-error":
            first.name = request.getServletPath();
            first.failure = new IllegalArgumentException("task");
            context.addListener(first);
            context.start(() -> { throw first.failure; });
            return;
        default:
            context.complete();
        }
    }

    public static class Trace implements AsyncListener {
        String name;
        AsyncContext context;
        ServletRequest request;
        ServletResponse response;
        IllegalArgumentException failure;

        @Override
        public void onComplete(AsyncEvent event) throws IOException {
            record("complete:" + name + ":" + (event.getAsyncContext() == context)
                    + ":" + (event.getThrowable() == null));
            if (request != null) {
                record("pair:" + (event.getSuppliedRequest() == request
                        && event.getSuppliedResponse() == response));
            }
            if ("first".equals(name)) {
                throw new IOException("listener failed");
            }
        }

        @Override
        public void onStartAsync(AsyncEvent event) {
            record("start:" + name + ":" + (event.getAsyncContext() == context));
            if ("retain".equals(name)) {
                event.getAsyncContext().addListener(this);
            }
        }

        @Override
        public void onTimeout(AsyncEvent event) throws IOException {
            record("timeout:" + (event.getThrowable() == null));
            if ("/timeout-dispatch".equals(name)) {
                event.getAsyncContext().dispatch("/recovered");
            } else {
                event.getSuppliedResponse().getWriter().write("timed out");
                event.getAsyncContext().complete();
            }
        }

        @Override
        public void onError(AsyncEvent event) throws IOException {
            record("error:" + event.getThrowable().getMessage());
            if (failure != null) {
                record("same:" + (event.getThrowable() == failure));
            }
            if ("/error".equals(name) || "/dispatch-error".equals(name)) {
                event.getAsyncContext().complete();
            }
        }
    }

    public static class NoDefaultConstructor extends Trace {
        public NoDefaultConstructor(int ignored) {}
    }
}
