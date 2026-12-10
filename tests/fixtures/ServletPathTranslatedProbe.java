import jakarta.servlet.ServletContext;
import jakarta.servlet.ServletException;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;

import java.io.IOException;
import java.io.InputStream;
import java.io.PrintWriter;
import java.lang.reflect.Modifier;

public final class ServletPathTranslatedProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        String info = request.getPathInfo();
        if ("/forward".equals(info)) {
            request.getRequestDispatcher("/probe/asset.txt").forward(request, response);
            return;
        }

        ServletContext context = request.getServletContext();
        PrintWriter writer = response.getWriter();
        writer.println("request=" + request.getServletPath() + ":" + info + ":"
                + request.getPathTranslated());
        try (InputStream resource = context.getResourceAsStream("/asset.txt")) {
            writer.println("packed=" + context.getRealPath("/asset.txt") + ":" + resource.read());
        }

        HttpServletRequest override = new HttpServletRequestWrapper(request) {
            @Override
            public String getPathTranslated() {
                return "/overridden";
            }
        };
        HttpServletRequestWrapper wrapper = new HttpServletRequestWrapper(override) {
            @Override
            public String getPathInfo() {
                return "/local-info";
            }
        };
        writer.println("wrapper=" + wrapper.getPathInfo() + ":" + wrapper.getPathTranslated());
        wrapper.setRequest(request);
        writer.println("rewrapped=" + wrapper.getPathInfo() + ":" + wrapper.getPathTranslated());

        try {
            writer.println("abstract=" + Modifier.isAbstract(HttpServletRequest.class
                    .getMethod("getPathTranslated").getModifiers()) + ":"
                    + Modifier.isAbstract(ServletContext.class.getMethod("getRealPath", String.class)
                    .getModifiers()));
        } catch (NoSuchMethodException failure) {
            throw new ServletException(failure);
        }
    }
}
