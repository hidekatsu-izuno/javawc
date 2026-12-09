import java.io.IOException;
import java.util.Arrays;
import jakarta.servlet.Filter;
import jakarta.servlet.FilterChain;
import jakarta.servlet.ReadListener;
import jakarta.servlet.ServletException;
import jakarta.servlet.ServletInputStream;
import jakarta.servlet.ServletOutputStream;
import jakarta.servlet.ServletRequest;
import jakarta.servlet.ServletResponse;
import jakarta.servlet.WriteListener;
import jakarta.servlet.annotation.WebFilter;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.HttpUpgradeHandler;
import jakarta.servlet.http.WebConnection;

@WebServlet(urlPatterns = {"/protocol", "/blocking", "/bulk", "/blocked", "/bad-protocol",
        "/upgrade-failure", "/quick", "/events"})
public class ServletUpgradeProbe extends HttpServlet {
    private static volatile boolean filtered;
    private static volatile int initialized;
    private static volatile int destroyed;
    private static volatile boolean bulkBlocked;

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        String path = request.getServletPath();
        if ("/quick".equals(path)) {
            response.getWriter().write("quick");
            return;
        }
        if ("/events".equals(path)) {
            response.getWriter().write(initialized + ":" + destroyed);
            return;
        }
        if ("/blocked".equals(path)) {
            response.getWriter().write(Boolean.toString(bulkBlocked));
            return;
        }
        if (!"javawc-test".equals(request.getHeader("Upgrade"))) {
            response.sendError(400);
            return;
        }
        response.setHeader("Upgrade", "/bad-protocol".equals(path) ? "unoffered" : "javawc-test");
        response.setHeader("Connection", "Upgrade");
        if ("/blocking".equals(path)) {
            request.upgrade(Blocking.class);
        } else if ("/bulk".equals(path)) {
            bulkBlocked = false;
            request.upgrade(Bulk.class);
        } else {
            filtered = false;
            request.upgrade(Protocol.class).configured = true;
            if ("/upgrade-failure".equals(path)) {
                throw new ServletException("upgrade request failed");
            }
        }
    }

    @WebFilter("/protocol")
    public static class UpgradeFilter implements Filter {
        @Override
        public void doFilter(ServletRequest request, ServletResponse response, FilterChain chain)
                throws IOException, ServletException {
            chain.doFilter(request, response);
            filtered = true;
        }
    }

    public static class Protocol implements HttpUpgradeHandler, ReadListener, WriteListener {
        boolean configured;
        private WebConnection connection;
        private ServletInputStream input;
        private ServletOutputStream output;
        private final byte[] pending = new byte[256];
        private int count;
        private boolean done;

        @Override
        public void init(WebConnection connection) {
            initialized++;
            this.connection = connection;
            try {
                input = connection.getInputStream();
                output = connection.getOutputStream();
                pending[count++] = (byte) (filtered && configured ? '+' : '-');
                input.setReadListener(this);
                output.setWriteListener(this);
            } catch (IOException error) {
                throw new IllegalStateException(error);
            }
        }

        @Override
        public synchronized void onDataAvailable() throws IOException {
            while (input.isReady() && !input.isFinished()) {
                int value = input.read();
                if (value < 0) {
                    break;
                }
                if (value == '!') {
                    done = true;
                    break;
                }
                pending[count++] = (byte) Character.toUpperCase((char) value);
            }
            send();
        }

        @Override
        public synchronized void onAllDataRead() throws IOException {
            done = true;
            send();
        }

        @Override
        public synchronized void onWritePossible() throws IOException {
            send();
        }

        private void send() throws IOException {
            if (count != 0 && output.isReady()) {
                output.write(pending, 0, count);
                count = 0;
                if (output.isReady()) {
                    output.flush();
                }
            }
            if (done && count == 0) {
                close();
            }
        }

        @Override
        public synchronized void onError(Throwable error) {
            try {
                close();
            } catch (IOException failure) {
                throw new IllegalStateException(failure);
            }
        }

        private void close() throws IOException {
            try {
                connection.close();
            } catch (Exception error) {
                throw new IOException(error);
            }
        }

        @Override
        public void destroy() {
            destroyed++;
        }
    }

    public static class Blocking implements HttpUpgradeHandler {
        @Override
        public void init(WebConnection connection) {
            initialized++;
            try (WebConnection open = connection) {
                ServletInputStream input = open.getInputStream();
                ServletOutputStream output = open.getOutputStream();
                output.write(input.read());
                output.write(input.read());
                output.flush();
            } catch (Exception error) {
                throw new IllegalStateException(error);
            }
        }

        @Override
        public void destroy() {
            destroyed++;
        }
    }

    public static class Bulk implements HttpUpgradeHandler, WriteListener {
        private static final int TOTAL = 24 * 1024 * 1024;
        private final byte[] bytes = new byte[32 * 1024];
        private WebConnection connection;
        private ServletOutputStream output;
        private int sent;

        @Override
        public void init(WebConnection connection) {
            initialized++;
            this.connection = connection;
            Arrays.fill(bytes, (byte) 'r');
            try {
                output = connection.getOutputStream();
                output.setWriteListener(this);
            } catch (IOException error) {
                throw new IllegalStateException(error);
            }
        }

        @Override
        public void onWritePossible() throws IOException {
            while (output.isReady()) {
                if (sent == TOTAL) {
                    close();
                    return;
                }
                output.write(bytes);
                sent += bytes.length;
            }
            bulkBlocked = true;
        }

        @Override
        public void onError(Throwable error) {
            try {
                close();
            } catch (IOException failure) {
                throw new IllegalStateException(failure);
            }
        }

        private void close() throws IOException {
            try {
                connection.close();
            } catch (Exception error) {
                throw new IOException(error);
            }
        }

        @Override
        public void destroy() {
            destroyed++;
        }
    }
}
