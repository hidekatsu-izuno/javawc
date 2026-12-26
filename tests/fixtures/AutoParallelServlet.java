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

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        HttpSession session = request.getSession();
        Integer previous = (Integer) session.getAttribute("calls");
        int count = previous == null ? 1 : previous + 1;
        session.setAttribute("calls", count);
        String answer = checked();
        if (request.isAsyncStarted() || request.getSession() != session)
            throw new AssertionError("wrong exchange after computation");
        response.getWriter().write(answer + "/" + count);
    }
}
