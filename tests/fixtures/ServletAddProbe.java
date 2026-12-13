import java.io.IOException;
import java.util.Set;
import jakarta.annotation.PostConstruct;
import jakarta.annotation.PreDestroy;
import jakarta.servlet.*;
import jakarta.servlet.http.*;
import jakarta.servlet.annotation.ServletSecurity.EmptyRoleSemantic;
import java.util.List;

public class ServletAddProbe extends HttpServlet {
    static String order = "";
    static String report;
    public static class Bootstrap implements ServletContainerInitializer {
        public void onStartup(Set<Class<?>> types, ServletContext context) {
            if (context.getServletRegistration("fixed") == null) {
                var fixed = context.addServlet("fixed", ServletAddProbe.class);
                fixed.addMapping("/fixed");
                fixed.setLoadOnStartup(2);
                var page = context.addJspFile("defaultPage", "/index.jsp");
                if (!"org.apache.jasper.servlet.JspServlet".equals(page.getClassName())
                        || !"/index.jsp".equals(page.getInitParameter("jspFile"))) {
                    throw new IllegalStateException("Wrong default JSP handler");
                }
            }
            var supplied = context.addServlet("supplied", new Supplied("kept"));
            var eager = context.addServlet("eager", Worker.class);
            var lazy = context.addServlet("lazy", "ServletAddProbe$Worker");
            supplied.setInitParameter("tag", "one");
            eager.setInitParameter("tag", "two");
            lazy.setInitParameter("tag", "three");
            supplied.addMapping("/supplied");
            eager.addMapping("/eager/*");
            lazy.addMapping("/lazy");
            var deny = new HttpConstraintElement(EmptyRoleSemantic.DENY);
            eager.setServletSecurity(new ServletSecurityElement(List.of(new HttpMethodConstraintElement("POST", deny))));
            context.addFilter("gate", Gate.class).addMappingForServletNames(null, false, "eager");
            eager.setLoadOnStartup(1);
            supplied.setLoadOnStartup(3);
            report = (context.addServlet("eager", Worker.class) == null) + " "
                + (context.addServlet("fixed", Worker.class) == null) + " "
                + lazy.addMapping("/fixed").contains("/fixed") + " "
                + context.getServletRegistration("supplied").getClassName().equals(Supplied.class.getName()) + " "
                + context.getServletRegistrations().containsKey("lazy");
            try { context.addServlet("", Worker.class); }
            catch (IllegalArgumentException expected) { report += " rejected"; }
        }
    }
    public static class Gate implements Filter {
        public void doFilter(ServletRequest req, ServletResponse res, FilterChain chain)
                throws IOException, ServletException {
            res.getWriter().print("filtered ");
            chain.doFilter(req, res);
        }
    }
    public static class Worker extends HttpServlet {
        String state = "new";
        int count;
        @PostConstruct private void setup() { state += "+"; }
        public void init() { order += getServletName() + " "; }
        protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
            res.getWriter().println(getServletName() + ":" + state + ":" + getInitParameter("tag") + ":" + ++count);
        }
        public void destroy() { System.out.println("servlet-destroy " + getServletName()); }
        @PreDestroy private void release() { System.out.println("servlet-release " + getServletName()); }
    }
    public static class Supplied extends Worker {
        public Supplied(String state) { this.state = state; }
    }
    public void init() { order += "fixed "; }
    protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException, ServletException {
        res.getWriter().print(order + report);
        try { getServletContext().addServlet("late", Worker.class); }
        catch (IllegalStateException expected) { res.getWriter().println(" closed"); }
        getServletContext().getNamedDispatcher("lazy").include(req, res);
    }
}
