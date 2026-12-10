import jakarta.servlet.ServletException;
import jakarta.servlet.ServletInputStream;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.PrintWriter;

@WebServlet("/body/*")
public final class ServletRequestReaderProbe extends HttpServlet {
    private interface BodyAccess {
        void open() throws IOException;
    }

    private static String access(BodyAccess view) {
        try {
            view.open();
            return "ok";
        } catch (IOException | IllegalStateException error) {
            return error.getClass().getSimpleName() + ":" + error.getMessage();
        }
    }

    @Override
    protected void doPost(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        String path = request.getPathInfo();
        if (path.equals("/forward")) {
            request.setAttribute("sourceReader", request.getReader());
            request.getRequestDispatcher("/body/reader").forward(new HttpServletRequestWrapper(request), response);
            return;
        }
        response.setContentType("text/plain; charset=UTF-8");
        PrintWriter out = response.getWriter();
        if (path.equals("/stream")) {
            ServletInputStream stream = request.getInputStream();
            out.println("same stream=" + (stream == request.getInputStream()));
            out.println("reader=" + access(() -> request.getReader()));
            request.setCharacterEncoding("ISO-8859-1");
            out.println("encoding=" + request.getCharacterEncoding());
            out.println("first byte=" + stream.read());
            return;
        }
        if (path.equals("/errors")) {
            out.println("reader=" + access(() -> request.getReader().readLine()));
            out.println("stream=" + access(() -> request.getInputStream()));
            return;
        }
        if (path.equals("/override")) {
            request.setCharacterEncoding("UTF-8");
        }
        if (path.equals("/form-first")) {
            out.println("body parameter before reader=" + request.getParameter("body"));
        }

        String encoding = request.getCharacterEncoding();
        BufferedReader reader = request.getReader();
        request.setCharacterEncoding("US-ASCII");
        out.println("encoding=" + encoding + ":" + request.getCharacterEncoding());
        out.println("same reader=" + (reader == request.getReader()));
        Object previous = request.getAttribute("sourceReader");
        if (previous != null) out.println("forward reader=" + (previous == reader));
        out.println("stream=" + access(() -> request.getInputStream()));
        out.println("parameters=" + request.getParameter("query") + ":" + request.getParameter("body"));
        reader.mark(256);
        String first = reader.readLine();
        reader.reset();
        out.println("first=" + first + ":" + reader.readLine());
        out.println("second=" + reader.readLine());
        out.println("eof=" + reader.read());
        reader.close();
        out.println("closed=" + access(() -> request.getReader().readLine()));
    }
}
