import jakarta.servlet.ServletException;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.io.PrintWriter;

public class BenchServlet extends HttpServlet {
    private static final class Item {
        final int id;
        final String name;
        final double price;
        final boolean active;

        Item(int id, String name, double price, boolean active) {
            this.id = id;
            this.name = name;
            this.price = price;
            this.active = active;
        }
    }

    @Override
    protected void doGet(HttpServletRequest req, HttpServletResponse resp)
            throws ServletException, IOException {
        String path = req.getServletPath();
        if ("/ping".equals(path)) {
            resp.setStatus(HttpServletResponse.SC_OK);
            resp.setContentType("text/plain;charset=UTF-8");
            resp.getWriter().write("OK\n");
            return;
        }
        if ("/json".equals(path)) {
            int n = parseIntParam(req.getParameter("n"), 20, 1, 500);
            Item[] items = new Item[n];
            for (int i = 0; i < n; i++) {
                items[i] = new Item(i + 1, "product-" + (i + 1), (i + 1) * 12.5, (i & 1) == 0);
            }
            StringBuilder sb = new StringBuilder(n * 80 + 64);
            sb.append("{\"count\":").append(n).append(",\"items\":[");
            for (int i = 0; i < n; i++) {
                if (i > 0) sb.append(',');
                Item it = items[i];
                sb.append("{\"id\":").append(it.id)
                  .append(",\"name\":\"").append(it.name)
                  .append("\",\"price\":").append(it.price)
                  .append(",\"active\":").append(it.active)
                  .append('}');
            }
            sb.append("]}\n");
            resp.setStatus(HttpServletResponse.SC_OK);
            resp.setContentType("application/json;charset=UTF-8");
            resp.getWriter().write(sb.toString());
            return;
        }
        if ("/compute".equals(path)) {
            int limit = parseIntParam(req.getParameter("n"), 50_000, 10, 1_000_000);
            boolean[] composite = new boolean[limit + 1];
            for (int i = 2; i * i <= limit; i++) {
                if (!composite[i]) {
                    for (int j = i * i; j <= limit; j += i) {
                        composite[j] = true;
                    }
                }
            }
            int count = 0;
            long sum = 0;
            for (int i = 2; i <= limit; i++) {
                if (!composite[i]) {
                    count++;
                    sum += i;
                }
            }
            resp.setStatus(HttpServletResponse.SC_OK);
            resp.setContentType("text/plain;charset=UTF-8");
            PrintWriter out = resp.getWriter();
            out.print("primes=");
            out.print(count);
            out.print(" sum=");
            out.print(sum);
            out.print('\n');
            return;
        }
        resp.sendError(HttpServletResponse.SC_NOT_FOUND);
    }

    private static int parseIntParam(String raw, int def, int min, int max) {
        if (raw == null || raw.isEmpty()) {
            return def;
        }
        try {
            int v = Integer.parseInt(raw);
            if (v < min) return min;
            if (v > max) return max;
            return v;
        } catch (NumberFormatException e) {
            return def;
        }
    }
}
