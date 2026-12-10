import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.WriteListener;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.HttpServletResponseWrapper;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.function.Supplier;

@WebServlet(urlPatterns = "/trailers", asyncSupported = true)
public class ServletResponseTrailersProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException {
        var wrapped = new HttpServletResponseWrapper(response);
        var mode = request.getParameter("mode");
        var count = new int[] {0};
        var stage = new String[] {"registered"};
        Supplier<Map<String, String>> supplier = () -> {
            count[0]++;
            if ("reentrant".equals(mode)) {
                try {
                    wrapped.flushBuffer();
                } catch (IOException failure) {
                    throw new IllegalStateException(failure);
                }
            }
            var fields = new LinkedHashMap<String, String>();
            fields.put("X-End", stage[0] + ":" + count[0]);
            fields.put("X-Extra", "second");
            fields.put("X-Latin", "caf\u00e9");
            fields.put("Content-Length", "99");
            return fields;
        };

        wrapped.setHeader("Trailer", "X-End, X-Extra, X-Latin, Content-Length");
        try {
            if ("late".equals(mode)) {
                wrapped.getWriter().print("already:");
                wrapped.flushBuffer();
            }
            wrapped.setTrailerFields(supplier);
        } catch (IllegalStateException expected) {
            wrapped.getWriter().print("unavailable");
            return;
        }
        if ("late".equals(mode)) {
            wrapped.getWriter().print("allowed");
            stage[0] = "late";
            return;
        }
        wrapped.setHeader("X-Identity", Boolean.toString(wrapped.getTrailerFields() == supplier));
        if ("clear".equals(mode) || "reset".equals(mode)) {
            if ("reset".equals(mode)) wrapped.reset();
            else wrapped.setTrailerFields(null);
            wrapped.setHeader("X-Cleared", Boolean.toString(wrapped.getTrailerFields() == null));
            wrapped.getWriter().print("cleared");
            return;
        }
        if ("empty".equals(mode) || "zero".equals(mode)) {
            if ("zero".equals(mode)) {
                wrapped.setContentLength(0);
                wrapped.flushBuffer();
            }
            stage[0] = mode;
            return;
        }
        if ("fixed".equals(mode)) wrapped.setContentLength(4);
        if ("buffer".equals(mode)) {
            wrapped.getWriter().print("discarded");
            wrapped.resetBuffer();
        }
        if ("async".equals(mode)) {
            var async = request.startAsync();
            async.start(() -> {
                try {
                    wrapped.getWriter().print("body");
                    wrapped.flushBuffer();
                    stage[0] = "async";
                } catch (IOException failure) {
                    throw new IllegalStateException(failure);
                } finally {
                    async.complete();
                }
            });
            return;
        }
        if ("nonblocking".equals(mode)) {
            var async = request.startAsync();
            wrapped.setContentLength(4);
            var output = wrapped.getOutputStream();
            output.setWriteListener(new WriteListener() {
                @Override
                public void onWritePossible() throws IOException {
                    if (output.isReady()) {
                        stage[0] = mode;
                        output.write("body".getBytes(StandardCharsets.US_ASCII));
                        output.close();
                        async.complete();
                    }
                }

                @Override
                public void onError(Throwable error) {
                    System.out.println("trailer-write-error|" + error.getClass().getName());
                    async.complete();
                }
            });
            return;
        }
        wrapped.getWriter().print("body");
        if ("flush".equals(mode) || "reentrant".equals(mode)) wrapped.flushBuffer();
        stage[0] = mode;
        if ("close".equals(mode)) {
            wrapped.getWriter().close();
            System.out.println("trailer-close|" + count[0]);
        }
    }
}
