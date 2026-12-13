import java.io.IOException;
import jakarta.servlet.*;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.*;

@WebServlet(name="api", urlPatterns="/api")
public final class ServletApiProbe extends HttpServlet {
    private static final class Input extends ServletInputStream {
        int position;
        @Override public int read() { return position == 6 ? -1 : ++position; }
        @Override public boolean isFinished() { return position == 6; }
        @Override public boolean isReady() { return true; }
        @Override public void setReadListener(ReadListener listener) {}
    }

    private static final class Output extends ServletOutputStream {
        @Override public void write(int b) {}
        @Override public boolean isReady() { return true; }
        @Override public void setWriteListener(WriteListener listener) {}
    }

    @Override protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException {
        var out = response.getWriter();
        var registration = (ServletRegistration.Dynamic) getServletContext().getServletRegistration("api");
        registration.setRunAsRole("operator");
        out.println(registration.getRunAsRole());
        Input in = new Input();
        byte[] head = in.readNBytes(2);
        byte[] middle = new byte[4];
        int count = in.readNBytes(middle, 1, 2);
        byte[] tail = in.readAllBytes();
        out.println(head[0] + " " + head[1] + " " + count + " " + middle[1] + " "
                + middle[2] + " " + tail[0] + " " + tail[1]);
        new Output().close();
        Cookie cookie = new Cookie("id", "42");
        out.println(cookie.toString());
        cookie.setPath("/");
        cookie.setHttpOnly(true);
        out.println(cookie.toString());
    }
}
