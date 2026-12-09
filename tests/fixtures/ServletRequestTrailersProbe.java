import jakarta.servlet.ReadListener;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;

@WebServlet(urlPatterns = {"/read", "/async", "/cancel"}, asyncSupported = true)
public class ServletRequestTrailersProbe extends HttpServlet {
    @Override
    protected void doPost(HttpServletRequest request, HttpServletResponse response)
            throws IOException {
        var wrapped = new HttpServletRequestWrapper(request);
        boolean before = wrapped.isTrailerFieldsReady();
        boolean premature = false;
        try {
            wrapped.getTrailerFields();
        } catch (IllegalStateException expected) {
            premature = true;
        }
        String start = before + ":" + premature;
        var input = wrapped.getInputStream();
        switch (wrapped.getServletPath()) {
            case "/cancel":
                int first = input.read();
                input.close();
                response.getWriter().println(start + ":" + first + ":" + wrapped.isTrailerFieldsReady());
                return;
            case "/async":
                var async = request.startAsync();
                var bytes = new ByteArrayOutputStream();
                input.setReadListener(new ReadListener() {
                    public void onDataAvailable() throws IOException {
                        while (input.isReady() && !input.isFinished()) {
                            int next = input.read();
                            if (next >= 0) {
                                bytes.write(next);
                            }
                        }
                    }

                    public void onAllDataRead() throws IOException {
                        report(wrapped, response, start, bytes.toByteArray());
                        async.complete();
                    }

                    public void onError(Throwable error) {
                        response.setStatus(500);
                        async.complete();
                    }
                });
                return;
            default:
                byte[] content = input.readAllBytes();
                input.close();
                report(wrapped, response, start, content);
        }
    }

    private static void report(HttpServletRequest request, HttpServletResponse response,
            String start, byte[] body) throws IOException {
        var fields = request.getTrailerFields();
        response.getWriter().println(start + ":" + request.isTrailerFieldsReady() + ":"
                + new String(body, StandardCharsets.UTF_8) + ":" + fields.size() + ":"
                + fields.get("x-digest") + ":" + fields.get("x-meta") + ":"
                + fields.containsKey("X-Digest") + ":" + request.getHeader("x-digest"));
    }
}
