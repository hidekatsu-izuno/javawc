import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.*;
import java.io.IOException;

@WebServlet("/compute")
public class AutoParallelServlet extends HttpServlet {
    private static final ThreadLocal<Object> marker = new ThreadLocal<>();

    static String checked() {
        Thread original = Thread.currentThread();
        Object value = new Object();
        if (marker.get() != null) throw new AssertionError("leaked ThreadLocal");
        marker.set(value);
        String answer = AutoParallelProbe.checksum();
        if (original != Thread.currentThread() || marker.get() != value)
            throw new AssertionError("wrong thread after computation");
        marker.remove();
        return answer;
    }

    private static final class Counter {
        int calls;
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        HttpSession session = request.getSession();
        Counter counter = (Counter) session.getAttribute("calls");
        if (counter == null) {
            counter = new Counter();
            session.setAttribute("calls", counter);
            session.setAttribute("alias", counter);
        }
        int count;
        synchronized (counter) {
            count = ++counter.calls;
        }
        String answer = checked();
        if (request.isAsyncStarted() || request.getSession() != session
                || session.getAttribute("alias") != counter)
            throw new AssertionError("wrong exchange after computation");
        response.getWriter().write(answer + "/" + count);
    }
}
