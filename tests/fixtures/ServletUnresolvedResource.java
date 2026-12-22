package probe;

import jakarta.annotation.Resource;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import javax.sql.DataSource;

public class ServletUnresolvedResource {
    public static class Base extends HttpServlet {
        String value = "initial";
        public void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
            res.getWriter().print(value);
        }
    }
    @WebServlet("/plain")
    public static class Plain extends Base {
        @Resource(name="absent") public void setValue(String value) { this.value = value; }
    }
    @WebServlet("/explicit")
    public static class Explicit extends Base {
        @Resource(name="alias", lookup="java:comp/env/absent")
        public void setValue(String value) { this.value = value; }
    }
    @WebServlet("/db")
    public static class Db extends Base {
        @Resource(name="jdbc/absent") DataSource ds;
    }
}
