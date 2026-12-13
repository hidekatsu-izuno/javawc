import jakarta.servlet.*;
import jakarta.servlet.annotation.ServletSecurity.EmptyRoleSemantic;
import jakarta.servlet.annotation.ServletSecurity.TransportGuarantee;
import jakarta.servlet.http.*;
import java.io.IOException;
import java.util.List;
import java.util.Set;

public class ServletDynamicSecurityProbe extends HttpServlet {
    private static String report;
    private static ServletRegistration.Dynamic registration;

    public static class Startup implements ServletContextListener {
        @Override public void contextInitialized(ServletContextEvent event) {
            registration = (ServletRegistration.Dynamic) event.getServletContext().getServletRegistration("rules");
            var deny = new HttpConstraintElement(EmptyRoleSemantic.DENY);
            var writer = new HttpConstraintElement(TransportGuarantee.NONE, "writer");
            var confidential = new HttpConstraintElement(TransportGuarantee.CONFIDENTIAL);
            var policy = new ServletSecurityElement(deny, List.of(
                new HttpMethodConstraintElement("GET"),
                new HttpMethodConstraintElement("POST", writer),
                new HttpMethodConstraintElement("PATCH", new HttpConstraintElement(TransportGuarantee.NONE, "**")),
                new HttpMethodConstraintElement("PUT", confidential)));
            var locked = (ServletRegistration.Dynamic) event.getServletContext().getServletRegistration("locked");
            Set<String> other = locked.setServletSecurity(new ServletSecurityElement(deny));
            registration.setServletSecurity(new ServletSecurityElement());
            Set<String> conflicts = registration.setServletSecurity(policy);
            report = other.isEmpty() + " " + conflicts.size() + " " + conflicts.contains("/fixed");
            registration.addMapping("/alias");
        }
    }

    @Override protected void service(HttpServletRequest req, HttpServletResponse res) throws IOException {
        String state = "accepted";
        try {
            registration.setServletSecurity(new ServletSecurityElement());
        } catch (IllegalStateException expected) {
            state = "closed";
        }
        res.getWriter().println(report + " " + state + " " + req.getMethod());
    }
}
