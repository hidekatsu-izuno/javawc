import jakarta.servlet.AsyncContext;
import jakarta.servlet.AsyncEvent;
import jakarta.servlet.AsyncListener;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.HttpServletResponseWrapper;
import java.io.IOException;

@WebServlet(urlPatterns = {"/begin/*", "/target/*", "/trace"}, asyncSupported = true)
public final class ServletAsyncAccessProbe extends HttpServlet {
    private volatile String trace = "";

    private void record(String value) {
        trace += value + ";";
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        String mode = request.getPathInfo();
        if (request.getServletPath().equals("/trace")) {
            response.getWriter().println(trace);
            return;
        }
        if (request.getServletPath().equals("/target")) {
            if (mode.equals("/restart")) {
                AsyncContext next = request.startAsync();
                record("restart:" + next.hasOriginalRequestAndResponse() + ":" + access(next));
                next.complete();
            }
            response.getWriter().println("target");
            return;
        }
        trace = "";
        HttpServletRequestWrapper wrappedRequest = new HttpServletRequestWrapper(request);
        HttpServletResponseWrapper wrappedResponse = new HttpServletResponseWrapper(response);
        AsyncContext context = request.startAsync(wrappedRequest, wrappedResponse);
        context.setTimeout(1000);
        record("active:" + (context.getRequest() == wrappedRequest) + ":" + (context.getResponse() == wrappedResponse)
                + ":" + context.hasOriginalRequestAndResponse() + ":" + context.getTimeout());
        context.addListener(new Recorder(wrappedRequest, wrappedResponse), wrappedRequest, wrappedResponse);
        switch (mode) {
        case "/invalid":
            try {
                context.dispatch("relative");
            } catch (IllegalArgumentException expected) {
                record("invalid:" + access(context));
            }
            context.dispatch("/target/valid");
            break;
        case "/complete":
            response.getWriter().println("complete");
            context.complete();
            record("complete-return:" + access(context));
            return;
        default:
            context.dispatch("/target" + mode);
        }
        record("dispatch-return:" + access(context) + ":" + context.hasOriginalRequestAndResponse());
    }

    private static String access(AsyncContext context) {
        String request;
        String response;
        try {
            request = context.getRequest() == null ? "null" : "live";
        } catch (IllegalStateException expected) {
            request = "closed";
        }
        try {
            response = context.getResponse() == null ? "null" : "live";
        } catch (IllegalStateException expected) {
            response = "closed";
        }
        return request + ":" + response;
    }

    private final class Recorder implements AsyncListener {
        private final HttpServletRequest request;
        private final HttpServletResponse response;

        Recorder(HttpServletRequest request, HttpServletResponse response) {
            this.request = request;
            this.response = response;
        }
        @Override
        public void onComplete(AsyncEvent event) {
            record("done:" + access(event.getAsyncContext()) + ":"
                    + (event.getSuppliedRequest() == request) + ":" + (event.getSuppliedResponse() == response));
        }
        @Override
        public void onTimeout(AsyncEvent event) {
            record("timeout");
        }

        @Override
        public void onError(AsyncEvent event) {
            record("error");
        }

        @Override
        public void onStartAsync(AsyncEvent event) {
            record("start:" + access(event.getAsyncContext()));
            event.getAsyncContext().addListener(this, request, response);
        }
    }
}
