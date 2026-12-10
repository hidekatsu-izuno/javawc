import java.io.IOException;
import jakarta.servlet.AsyncContext;
import jakarta.servlet.ServletException;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet(urlPatterns = {"/start/*", "/forward/*", "/resumed"}, asyncSupported = true)
public class ServletForwardAsyncProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws ServletException, IOException {
        switch (request.getDispatcherType()) {
        case REQUEST:
            response.getWriter().write("discarded;");
            request.getRequestDispatcher("/forward" + request.getPathInfo()).forward(request, response);
            if ("/sync".equals(request.getPathInfo())) {
                if (!response.isCommitted()) {
                    throw new ServletException("synchronous forward did not commit");
                }
                response.getWriter().write("after-close;");
            }
            return;
        case ASYNC:
            response.setStatus(203);
            response.setHeader("X-Completion", "dispatch");
            response.getWriter().write("resumed;");
            return;
        case FORWARD:
            response.getWriter().write("forwarded;");
            switch (request.getPathInfo()) {
            case "/nested":
                request.getRequestDispatcher("/forward/task").forward(request, response);
                return;
            case "/flush":
                response.flushBuffer();
                // The async task must be able to write even though headers have been committed.
            case "/task":
                runTask(request.startAsync());
                return;
            case "/dispatch":
                request.startAsync().dispatch("/resumed");
                return;
            case "/complete":
                request.startAsync().complete();
                return;
            default:
                return;
            }
        default:
            throw new ServletException("unexpected dispatcher " + request.getDispatcherType());
        }
    }

    private static void runTask(AsyncContext context) {
        context.setTimeout(2000);
        context.start(() -> {
            var response = (HttpServletResponse) context.getResponse();
            response.setStatus(202);
            response.setHeader("X-Completion", "task");
            try {
                response.getWriter().write("task;");
            } catch (IOException error) {
                throw new IllegalStateException(error);
            }
            context.complete();
        });
    }
}
