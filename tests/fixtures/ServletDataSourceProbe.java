package probe;

import jakarta.annotation.Resource;
import jakarta.annotation.Resources;
import jakarta.annotation.sql.DataSourceDefinition;
import jakarta.annotation.sql.DataSourceDefinitions;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.*;
import java.io.*;
import java.sql.*;
import java.util.logging.Logger;
import javax.naming.*;
import javax.sql.DataSource;

@WebServlet("/")
@Resources({
    @Resource(name="jdbc/fromClass", lookup="java:comp/env/jdbc/alias", type=DataSource.class),
    @Resource(name="jdbc/byClass", lookup="java:comp/env/jdbc/fromClass", type=DataSource.class)
})
@DataSourceDefinitions({
    @DataSourceDefinition(name="java:app/jdbc/orders", className="probe.ServletDataSourceProbe$Source",
            transactional=false, serverName="example.invalid", portNumber=8123,
            properties={"label=a=b", "enabled=true"}),
    @DataSourceDefinition(name="jdbc/retry", className="probe.ServletDataSourceProbe$Source",
            properties={"failOnce=true"})
})
public class ServletDataSourceProbe extends HttpServlet {
    static int instances;
    static boolean failed;
    // The descriptor overrides this lookup. It must not initialize orders.
    @Resource(name="jdbc/alias", lookup="java:app/jdbc/orders") private DataSource injected;
    @Resource(lookup="java:comp/env/jdbc/byClass") private DataSource byField;
    private DataSource bySetter;
    private DataSource direct;
    @Resource(lookup="java:comp/env/jdbc/fromClass")
    private void setURLSource(DataSource value) { bySetter = value; }
    public static class Source implements DataSource {
        String url, user, password, server, label;
        boolean enabled;
        int port, timeout;
        public Source() { instances++; }
        public void setURL(String v) { url = v; }
        public void setUser(String v) { user = v; }
        public void setPassword(String v) { password = v; }
        public void setServerName(String v) { server = v; }
        public void setPortNumber(int v) { port = v; }
        public void setLabel(String v) { label = v; }
        public void setEnabled(boolean v) { enabled = v; }
        public void setFailOnce(boolean v) {
            if (v && !failed) {
                failed = true;
                throw new IllegalStateException("retry");
            }
        }
        public void setLoginTimeout(int v) { timeout = v; }
        public int getLoginTimeout() { return timeout; }
        public Connection getConnection() { throw new AssertionError(); }
        public Connection getConnection(String u, String p) { throw new AssertionError(); }
        public Logger getParentLogger() { return null; }
        public PrintWriter getLogWriter() { return null; }
        public void setLogWriter(PrintWriter w) {}
        public boolean isWrapperFor(Class<?> t) { return false; }
        public <T> T unwrap(Class<T> t) { throw new UnsupportedOperationException(); }
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res)
            throws IOException, jakarta.servlet.ServletException {
        try {
            InitialContext ctx = new InitialContext();
            Context env = (Context) ctx.lookup("java:comp/env");
            Source xml = (Source) env.lookup("jdbc/xml");
            if (byField != xml || bySetter != xml || env.lookup("jdbc/byClass") != xml ||
                    env.lookup("probe.ServletDataSourceProbe/byField") != xml ||
                    env.lookup("probe.ServletDataSourceProbe/URLSource") != xml)
                throw new AssertionError("resource aliases");
            if (xml != direct || xml != injected || xml != env.lookup("jdbc/alias") || xml.timeout != 12 ||
                    !"jdbc:test".equals(xml.url) || !"sample".equals(xml.user) ||
                    !"fake=only".equals(xml.password) || xml.server != null)
                throw new AssertionError("XML configuration or identity");
            int before = instances;
            ctx.list("java:app/jdbc").close();
            if (instances != before) throw new AssertionError("eager listing");
            Source app = (Source) ctx.lookup("java:app/jdbc/orders");
            if (app == xml || !app.enabled || app.port != 8123 || !"a=b".equals(app.label)
                    || !"example.invalid".equals(app.server) || app != ctx.lookup("java:app/jdbc/orders"))
                throw new AssertionError("annotation configuration or identity");
            if (!failed) {
                try { env.lookup("jdbc/retry"); throw new AssertionError("setter did not fail"); }
                catch (IllegalStateException expected) {}
            }
            if (env.lookup("jdbc/retry") != env.lookup("jdbc/retry")) throw new AssertionError("cache");
            req.setAttribute("counts", before + "/" + instances);
            req.setAttribute("expected", injected);
            req.getRequestDispatcher("/WEB-INF/named.jsp").forward(req, res);
        } catch (NamingException e) { throw new IOException(e); }
    }
}
