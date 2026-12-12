import jakarta.servlet.ServletContext;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.PushBuilder;
import java.io.IOException;
import java.io.PrintWriter;

public class ServletContextLookupProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        response.setContentType("text/plain;charset=UTF-8");
        PrintWriter out = response.getWriter();
        ServletContext context = getServletContext();
        out.println("no jsp " + (context.getJspConfigDescriptor() == null));
        String server = context.getVirtualServerName();
        out.println("server " + !server.isEmpty() + " "
                + server.equals(request.getServletContext().getVirtualServerName()));
        for (String path : new String[] {null, "", "relative", "/", "/missing", "/app/x", "/a##1"}) {
            ServletContext found = context.getContext(path);
            out.println(path + " " + (found == null ? "null" : found == context ? "self" : "other"));
        }
        context.setAttribute("lookup", request.getRequestURI());
        out.println("shared " + context.getContext("/").getAttribute("lookup"));
        context.removeAttribute("lookup");
        for (HttpServletRequest source : new HttpServletRequest[] {
                request, new HttpServletRequestWrapper(request)}) {
            PushBuilder push = source.newPushBuilder();
            out.println("push " + (push != null));
            if (push != null) {
                push.method("GET").path("/style.css").setHeader("Accept", "text/css").push();
            }
        }
        for (String header : new String[] {"Authorization", "AUTHORIZATION-Info", "CoOkIe2",
                "x-forwarded-for", "Forwarded", "Proxy-Authorization", "X-Authorization",
                "Set-Cookie", "X-Forward", "", "Content-Type"}) {
            out.println(header + " " + isSensitiveHeader(header));
        }
        try {
            isSensitiveHeader(null);
        } catch (NullPointerException ex) {
            out.println("null header");
        }
    }
}
