import java.io.IOException;
import jakarta.servlet.AsyncContext;
import jakarta.servlet.DispatcherType;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet(urlPatterns = {"/probe/*", "/target/*"}, asyncSupported = true)
public final class ServletAsyncPathFailureProbe extends HttpServlet {
    private static final String DETAILS = "dispatch-failure";

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        if (request.getDispatcherType() == DispatcherType.ASYNC) {
            response.getWriter().println(request.getAttribute(DETAILS) + "|"
                    + request.getServletPath() + "|" + request.getPathInfo()
                    + "|" + request.getQueryString() + "|" + request.getParameter("x"));
            return;
        }
        String mode = request.getPathInfo();
        AsyncContext async = request.startAsync();
        async.setTimeout(1500);
        try {
            switch (mode) {
            case "/relative":
                async.dispatch("target/ok");
                break;
            case "/relative-context":
                async.dispatch(getServletContext(), "target/ok");
                break;
            case "/empty":
                async.dispatch("");
                break;
            case "/null":
                async.dispatch((String) null);
                break;
            case "/null-context":
                async.dispatch(null, "/target/ok");
                break;
            case "/null-context-path":
                async.dispatch(getServletContext(), null);
                break;
            case "/above-root":
                async.dispatch("/../outside");
                break;
            case "/bad-percent":
                async.dispatch("/target/%zz");
                break;
            case "/encoded-separator":
                async.dispatch("/target/a%2fb");
                break;
            case "/missing":
                async.dispatch("/ordinary-missing?x=still-valid");
                break;
            case "/valid-context":
                async.dispatch(getServletContext(), "/target/second?x=second");
                break;
            case "/queued":
                async.dispatch("/target/first?x=first");
                try {
                    async.dispatch((String) null);
                } catch (RuntimeException failure) {
                    request.setAttribute(DETAILS, failure.getClass().getSimpleName());
                }
                break;
            case "/completed":
            case "/completed-null":
                async.complete();
                try {
                    async.dispatch(mode.equals("/completed") ? "/target/ok" : null);
                } catch (RuntimeException failure) {
                    response.getWriter().println(failure.getClass().getSimpleName());
                }
                break;
            default:
                throw new AssertionError(mode);
            }
        } catch (RuntimeException failure) {
            request.setAttribute(DETAILS, failure.getClass().getSimpleName() + ":"
                    + (async.getRequest() == request) + ":" + request.isAsyncStarted());
            async.dispatch("/target/recovered?x=recovery");
        }
    }
}
