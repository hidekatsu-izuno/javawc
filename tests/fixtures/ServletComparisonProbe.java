import jakarta.servlet.ServletException;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.*;
import java.io.IOException;
import java.util.function.BiConsumer;

@WebServlet("/compare")
public class ServletComparisonProbe extends HttpServlet {
    public enum Phase {
        ZETA, ALPHA;
        public String toString() { return "display"; }
    }

    public static final class Rank implements Comparable<Rank> {
        private final int rank;
        Rank(int rank) { this.rank = rank; }
        public int compareTo(Rank other) { return Integer.compare(rank, other.rank); }
        public String toString() { return "same"; }
    }

    public static final class Top implements Comparable<Object> {
        public int compareTo(Object other) { return 1; }
    }

    public static void values(BiConsumer<String, Object> put) {
        put.accept("first", Phase.ZETA);
        put.accept("second", Phase.ALPHA);
        put.accept("top", new Top());
        put.accept("plain", new Object());
        put.accept("low", new Rank(1));
        put.accept("high", new Rank(2));
    }

    protected void doGet(HttpServletRequest req, HttpServletResponse res)
            throws IOException, ServletException {
        values(req::setAttribute);
        req.getRequestDispatcher("/WEB-INF/check.jsp").forward(req, res);
    }
}
