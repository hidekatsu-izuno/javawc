import jakarta.annotation.security.DeclareRoles;
import jakarta.annotation.security.RunAs;
import jakarta.servlet.ServletContext;
import jakarta.servlet.ServletContextEvent;
import jakarta.servlet.ServletContextListener;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;

@DeclareRoles("annotated")
@RunAs("report")
public class ServletDeclareRolesProbe extends HttpServlet {
    @DeclareRoles("after")
    public static class NotRegistered {}

    @DeclareRoles("listener")
    public static class Startup implements ServletContextListener {
        @Override
        public void contextInitialized(ServletContextEvent event) {
            ServletContext context = event.getServletContext();
            context.declareRoles();
            context.declareRoles("reader", "reader", "**");
            String errors = "";
            for (String[] roles : new String[][] {null, {null}, {"writer", "", "after"}}) {
                try {
                    context.declareRoles(roles);
                } catch (IllegalArgumentException expected) {
                    errors += "rejected ";
                }
            }
            context.setAttribute("startup", errors);
        }
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        response.setContentType("text/plain;charset=UTF-8");
        var out = response.getWriter();
        out.println(getServletContext().getAttribute("startup"));
        out.println("run as " + getServletContext().getServletRegistration("roles").getRunAsRole());
        out.println(request.getRemoteUser() + " " + request.isUserInRole("reader")
                + " " + request.isUserInRole("writer") + " " + request.isUserInRole("**"));
        try {
            getServletContext().declareRoles((String[]) null);
        } catch (IllegalStateException expected) {
            out.println("closed");
        }
    }
}
