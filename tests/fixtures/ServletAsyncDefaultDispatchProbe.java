import jakarta.servlet.AsyncContext;
import jakarta.servlet.DispatcherType;
import jakarta.servlet.ReadListener;
import jakarta.servlet.ServletException;
import jakarta.servlet.ServletInputStream;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.HttpServletResponseWrapper;
import java.io.IOException;
import java.util.Arrays;

@WebServlet(urlPatterns = {
        "/default", "/wrapped", "/wrapped-context", "/explicit", "/explicit-query",
        "/target", "/forward", "/forward-supplied", "/forward-later", "/forward-target", "/restart",
        "/restart-target", "/read-later"
}, asyncSupported = true)
public final class ServletAsyncDefaultDispatchProbe extends HttpServlet {
    @Override
    protected void doPost(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        doGet(request, response);
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        if (request.getDispatcherType() == DispatcherType.ASYNC) {
            if (request.getServletPath().equals("/restart-target")
                    && request.getAttribute("restarted") == null) {
                request.setAttribute("restarted", true);
                request.startAsync().dispatch();
                return;
            }
            response.setHeader("X-Async-Target", request.getServletPath());
            response.getWriter().println(
                    request.getServletPath() + "|" + request.getRequestURI() + "|"
                    + request.getQueryString() + "|" + Arrays.toString(request.getParameterValues("x"))
                    + "|" + request.getAttribute(AsyncContext.ASYNC_REQUEST_URI)
                    + "|" + request.getAttribute(AsyncContext.ASYNC_QUERY_STRING)
                    + "|" + (request instanceof TargetRequest)
                    + "|" + (response instanceof TargetResponse));
            return;
        }
        switch (request.getServletPath()) {
            case "/default":
                request.startAsync().dispatch();
                break;
            case "/wrapped":
            case "/wrapped-context":
                var wrapped = new TargetRequest(request);
                var output = new TargetResponse(response);
                AsyncContext context = request.startAsync(wrapped, output);
                if (context.getRequest() != wrapped || context.getResponse() != output
                        || context.hasOriginalRequestAndResponse()) {
                    throw new IllegalStateException("the supplied wrappers did not retain ownership");
                }
                wrapped.context = request.getServletPath().equals("/wrapped") ? "" : "/logical";
                wrapped.uri = wrapped.context + "/target";
                context.dispatch();
                break;
            case "/explicit":
                request.startAsync().dispatch("/target");
                break;
            case "/explicit-query":
                request.startAsync().dispatch("/target?x=dispatch");
                break;
            case "/forward":
            case "/forward-supplied":
            case "/forward-later":
                request.setAttribute("forward-mode", request.getServletPath());
                request.getRequestDispatcher("/forward-target?x=forward").forward(request, response);
                break;
            case "/forward-target":
                String mode = (String) request.getAttribute("forward-mode");
                if ("/forward-later".equals(mode)) {
                    var entering = new HttpServletRequestWrapper(request);
                    AsyncContext deferred = request.startAsync(entering, response);
                    deferred.start(deferred::dispatch);
                } else {
                    AsyncContext forwarded = "/forward-supplied".equals(mode)
                            ? request.startAsync(request, response) : request.startAsync();
                    forwarded.dispatch();
                }
                break;
            case "/read-later":
                dispatchAfterReading(request, response);
                break;
            case "/restart":
                request.startAsync().dispatch("/restart-target?x=restart");
                break;
            default:
                throw new IllegalStateException(request.getRequestURI());
        }
    }

    private static void dispatchAfterReading(HttpServletRequest request, HttpServletResponse response)
            throws IOException {
        var wrapped = new TargetRequest(request);
        var output = new TargetResponse(response);
        AsyncContext context = request.startAsync(wrapped, output);
        ServletInputStream input = request.getInputStream();
        input.setReadListener(new ReadListener() {
            @Override
            public void onDataAvailable() throws IOException {
                while (input.isReady() && !input.isFinished()) {
                    input.read();
                }
            }

            @Override
            public void onAllDataRead() {
                wrapped.uri = "/target";
                context.dispatch();
            }

            @Override
            public void onError(Throwable failure) {
                response.setStatus(500);
                context.complete();
            }
        });
    }

    private static final class TargetRequest extends HttpServletRequestWrapper {
        String uri;
        String context = "";

        TargetRequest(HttpServletRequest request) {
            super(request);
            uri = request.getRequestURI();
        }

        @Override
        public String getRequestURI() {
            return getDispatcherType() == DispatcherType.ASYNC ? super.getRequestURI() : uri;
        }

        @Override
        public String getContextPath() {
            return getDispatcherType() == DispatcherType.ASYNC ? super.getContextPath() : context;
        }
    }

    private static final class TargetResponse extends HttpServletResponseWrapper {
        TargetResponse(HttpServletResponse response) {
            super(response);
        }
    }
}
