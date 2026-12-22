import jakarta.servlet.ServletException;
import jakarta.servlet.jsp.HttpJspPage;
import jakarta.servlet.jsp.JspPage;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.jsp.jstl.core.LoopTagStatus;
import java.io.IOException;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;

public final class ServletPageObjects extends HttpServlet {
    public static final class RewriteFilter extends org.xml.sax.helpers.XMLFilterImpl {
        @Override
        public void characters(char[] text, int start, int length) throws org.xml.sax.SAXException {
            char[] upper = new String(text, start, length).toUpperCase(java.util.Locale.ROOT).toCharArray();
            super.characters(upper, 0, upper.length);
        }
    }

    public static final class SqlFactory implements javax.naming.spi.InitialContextFactory {
        public javax.naming.Context getInitialContext(java.util.Hashtable<?, ?> env)
                throws javax.naming.NamingException {
            return new SqlContext(false);
        }
    }

    public static final class InvalidSqlFactory implements javax.naming.spi.InitialContextFactory {
        public javax.naming.Context getInitialContext(java.util.Hashtable<?, ?> env)
                throws javax.naming.NamingException {
            return new SqlContext(false) {
                @Override public Object lookup(String name) { return "not a Context"; }
            };
        }
    }

    private static class SqlContext extends javax.naming.InitialContext {
        private final boolean component;
        SqlContext(boolean component) throws javax.naming.NamingException {
            super(true);
            this.component = component;
        }
        @Override public Object lookup(String name) throws javax.naming.NamingException {
            if (!component && "java:comp/env".equals(name)) return new SqlContext(true);
            if (component && "jdbc/orders".equals(name)) {
                return new JdbcRecord().proxy(javax.sql.DataSource.class);
            }
            if (component && "jdbc/null".equals(name)) return null;
            // This name is also a valid fixture URL. Only a naming failure
            // should permit fallback to the registered JDBC driver.
            if (component && "jdbc:fixture:shadow".equals(name)) return "wrong type";
            throw new javax.naming.NameNotFoundException(name);
        }
        @Override public void close() {}
    }

    public static final class FixtureDriver implements java.sql.Driver {
        private final boolean registered;
        public FixtureDriver() { this(false); }
        FixtureDriver(boolean registered) { this.registered = registered; }
        public boolean acceptsURL(String url) { return url.startsWith("jdbc:fixture:"); }
        public java.sql.Connection connect(String url, java.util.Properties info) throws java.sql.SQLException {
            if (!acceptsURL(url)) return null;
            if (url.endsWith(":direct")) {
                if (registered || !"user+1".equals(info.getProperty("user"))
                        || !"sample".equals(info.getProperty("password"))) throw new java.sql.SQLException("direct");
            } else {
                if (!registered) return null;
                if (url.endsWith(":registered")) {
                    if (!"registered".equals(info.getProperty("user")) || info.containsKey("password"))
                        throw new java.sql.SQLException("fallback");
                } else if (!info.isEmpty()) throw new java.sql.SQLException("anonymous");
            }
            return (java.sql.Connection) new JdbcRecord().proxy(java.sql.Connection.class);
        }
        public java.sql.DriverPropertyInfo[] getPropertyInfo(String url, java.util.Properties p) {
            return new java.sql.DriverPropertyInfo[0];
        }
        public int getMajorVersion() { return 1; }
        public int getMinorVersion() { return 0; }
        public boolean jdbcCompliant() { return false; }
        public java.util.logging.Logger getParentLogger() throws java.sql.SQLFeatureNotSupportedException {
            throw new java.sql.SQLFeatureNotSupportedException();
        }
    }

    public static final class JdbcRecord implements java.lang.reflect.InvocationHandler {
        final StringBuilder trace = new StringBuilder();
        int position;
        boolean fail;
        String failAt;
        public String getTrace() { return trace.toString(); }
        Object proxy(Class<?> type) {
            return java.lang.reflect.Proxy.newProxyInstance(ServletPageObjects.class.getClassLoader(),
                new Class<?>[]{type}, this);
        }
        public Object invoke(Object receiver, java.lang.reflect.Method method, Object[] args) throws java.sql.SQLException {
            String name = method.getName();
            if (name.equals(failAt)) {
                trace.append("error(").append(name).append(");");
                throw new java.sql.SQLException(name);
            }
            if ("getConnection".equals(name)) return proxy(java.sql.Connection.class);
            if ("getTransactionIsolation".equals(name)) return java.sql.Connection.TRANSACTION_READ_COMMITTED;
            if ("setTransactionIsolation".equals(name) || "setAutoCommit".equals(name)) {
                trace.append(name).append('=').append(args[0]).append(';');
            }
            if ("commit".equals(name) || "rollback".equals(name)) trace.append(name).append(';');
            if ("prepareStatement".equals(name)) {
                fail = "fail".equals(args[0]);
                trace.append('[').append(args[0].toString().trim()).append(']');
                return proxy(java.sql.PreparedStatement.class);
            }
            if ("setObject".equals(name)) {
                Object value = args[1];
                if (value instanceof java.util.Date) value = value.getClass().getName();
                trace.append(args[0]).append('=').append(value).append(';');
            }
            if ("executeUpdate".equals(name)) {
                if (fail) throw new java.sql.SQLException("fixture");
                return 3;
            }
            if ("executeQuery".equals(name)) {
                position = 0;
                return proxy(java.sql.ResultSet.class);
            }
            if ("getMetaData".equals(name)) return proxy(java.sql.ResultSetMetaData.class);
            if ("getColumnCount".equals(name)) return 2;
            if ("getColumnName".equals(name) || "getColumnLabel".equals(name))
                return ((Integer) args[0]) == 1 ? "ID" : "Label";
            if ("next".equals(name)) return ++position <= 3;
            if ("getObject".equals(name)) {
                if (((Integer) args[0]) == 1) return position;
                return "item" + position;
            }
            if ("wasNull".equals(name)) return false;
            if ("close".equals(name) && receiver instanceof java.sql.Connection) trace.append("closed");
            return null;
        }
    }
    public static final class Settings {
        private int leftChoice, rightChoice;
        public void setLeftChoice(int value) { leftChoice = value; }
        public void setRightChoice(int value) { rightChoice = value; }
        public int getLeftChoice() { return leftChoice; }
        public int getRightChoice() { return rightChoice; }
        private java.io.Reader source;
        public void setImportSource(java.io.Reader value) { source = value; }
        public int getImportChar() throws IOException { return source.read(); }
        public boolean isImportClosed() {
            try {
                source.read();
                return false;
            } catch (IOException expected) {
                return true;
            }
        }
        private LoopTagStatus observedRow;
        public void setObservedRow(LoopTagStatus value) { observedRow = value; }
        public String getRowSummary() {
            return observedRow.getCurrent() + ":" + observedRow.getIndex() + ":" + observedRow.getCount()
                + ":" + observedRow.isFirst() + ":" + observedRow.isLast() + ":" + observedRow.getBegin()
                + ":" + observedRow.getEnd() + ":" + observedRow.getStep();
        }
        private String title = "original";
        private int count;
        private boolean enabled;
        private long total;
        private double ratio;
        private char initial;
        private int[] numbers;
        private Throwable problem;
        public long getTotal() { return total; }
        public void setTotal(long value) { total = value; }
        public double getRatio() { return ratio; }
        public void setRatio(double value) { ratio = value; }
        public char getInitial() { return initial; }
        public void setInitial(char value) { initial = value; }
        public int[] getNumbers() { return numbers; }
        public void setNumbers(int[] values) { numbers = values; }
        public void setRewrite(String[] values) { if (values != null) values[0] = "rewritten"; }
        public void setProblem(Throwable value) { problem = value; }
        public boolean isCaught() { return problem != null; }
        public String getFailureType() { return problem.getClass().getName(); }
        public void setTitle(Object value) { throw new AssertionError("wrong overload"); }
        public String getTitle() { return title; }
        public void setTitle(String value) { title = value; }
        public int getCount() { return count; }
        public void setCount(int value) { count = value; }
        public boolean isEnabled() { return enabled; }
        public void setEnabled(boolean value) { enabled = value; }
        public String getReadOnly() { return "fixed"; }
    }

    @Override
    protected void doGet(HttpServletRequest req, HttpServletResponse res)
            throws IOException, ServletException {
        if (req.getParameter("contextApi") != null) {
            res.setContentType("text/plain;charset=UTF-8");
            ServletPageContext.check(req, res.getWriter());
            return;
        }
        if (req.getParameter("pageApi") != null) {
            res.setContentType("text/plain;charset=UTF-8");
            req.getRequestDispatcher("/WEB-INF/pageApi.jsp").include(req, res);
            Object instance = req.getAttribute("pageInstance");
            res.getWriter().print((instance instanceof JspPage) + ":" + (instance instanceof HttpJspPage) + ":");
            HttpJspPage page = (HttpJspPage) instance;
            res.getWriter().print(page.getServletInfo() + ":");
            res.getWriter().print((page.getServletConfig() != null) + ":");
            res.getWriter().print((page.getServletConfig().getServletContext() == getServletContext()) + ":");
            req.setAttribute("secondCall", "direct");
            page._jspService(req, res);
            res.getWriter().print(instance == req.getAttribute("pageInstance"));
            return;
        }
        if (req.getParameter("filterXml") != null) {
            req.setAttribute("rewrite", new RewriteFilter());
            req.getRequestDispatcher("/WEB-INF/xmlFilter.jsp").forward(req, res);
            return;
        }
        boolean invalidContext = "invalidContext".equals(req.getParameter("sql"));
        if ("source".equals(req.getParameter("sql")) || invalidContext) {
            FixtureDriver driver = new FixtureDriver(true);
            req.setAttribute("settings", new Settings());
            String key = javax.naming.Context.INITIAL_CONTEXT_FACTORY;
            String previous = System.setProperty(key, invalidContext
                    ? InvalidSqlFactory.class.getName() : SqlFactory.class.getName());
            try {
                java.sql.DriverManager.registerDriver(driver);
                try {
                    req.getRequestDispatcher("/WEB-INF/sqlSource.jsp").forward(req, res);
                } finally {
                    java.sql.DriverManager.deregisterDriver(driver);
                }
            } catch (java.sql.SQLException e) {
                throw new ServletException(e);
            } finally {
                if (previous == null) System.clearProperty(key);
                else System.setProperty(key, previous);
            }
            return;
        }
        if (req.getParameter("sql") != null) {
            JdbcRecord record = new JdbcRecord();
            req.setAttribute("db", record.proxy(javax.sql.DataSource.class));
            req.setAttribute("record", record);
            if ("transaction".equals(req.getParameter("sql"))) {
                JdbcRecord unavailable = new JdbcRecord();
                unavailable.failAt = "getConnection";
                req.setAttribute("unavailable", unavailable.proxy(javax.sql.DataSource.class));
                JdbcRecord interrupted = new JdbcRecord();
                interrupted.failAt = "commit";
                req.setAttribute("interrupted", interrupted.proxy(javax.sql.DataSource.class));
                req.setAttribute("interruptedRecord", interrupted);
            }
            req.setAttribute("stamp", new java.util.Date(0L));
            String sqlPage = "query".equals(req.getParameter("sql")) ? "sqlQuery.jsp" : "sqlUpdate.jsp";
            if ("transaction".equals(req.getParameter("sql"))) sqlPage = "sqlTransaction.jsp";
            req.getRequestDispatcher("/WEB-INF/" + sqlPage).forward(req, res);
            return;
        }
        if (req.getParameter("field") != null) {
            req.setAttribute("settings", new Settings());
            req.getRequestDispatcher("/WEB-INF/loopStatus.jsp").forward(req, res);
            return;
        }
        if (req.getParameter("date") != null) {
            req.setAttribute("stamp", new java.util.Date(0L));
            String page = req.getParameter("xml") == null ? "formatDate.jsp" : "formatDate.jspx";
            req.getRequestDispatcher("/WEB-INF/" + page).forward(req, res);
            return;
        }
        boolean fill = req.getParameter("fill") != null;
        ArrayList<String> items = new ArrayList<>();
        HashMap<String, String> labels = new HashMap<>();
        if (fill) {
            items.add("a");
            items.add("b");
            labels.put("key", "value");
        }
        req.setAttribute("lastChar", Character.valueOf((char) 65535));
        req.setAttribute("decimalAmount", new java.math.BigDecimal("2.00"));
        req.setAttribute("hugeInteger", new java.math.BigInteger("9007199254740993"));
        Settings settings = new Settings();
        req.setAttribute("settings", settings);
        HashMap<Object, Object> keyed = new HashMap<>();
        keyed.put(1L, "long");
        keyed.put("1", "string");
        keyed.put("data", items);
        keyed.put("nested", new Object[]{settings});
        req.setAttribute("keyed", keyed);
        req.setAttribute("bag", new HashMap<String, Object>());
        req.setAttribute("items", items);
        req.getServletContext().setAttribute("labels", labels);
        req.setAttribute("cursor", items.iterator());
        req.setAttribute("fresh", items.iterator());
        req.setAttribute("more", Collections.enumeration(items));
        req.setAttribute("enumeration", Collections.enumeration(items));
        req.setAttribute("words", fill ? new String[]{"A", null, "B"} : new String[0]);
        req.setAttribute("objects", fill ? new Object[]{"A", 42, null, false} : new Object[0]);
        req.setAttribute("ints", fill ? new int[]{-3, 0, 12} : new int[0]);
        req.setAttribute("text", fill ? "X💻" : "");
        req.getRequestDispatcher("/WEB-INF/objects.jsp").forward(req, res);
    }
}
