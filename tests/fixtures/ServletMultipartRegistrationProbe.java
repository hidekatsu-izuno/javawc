import jakarta.servlet.ServletContext;
import jakarta.servlet.ServletContextEvent;
import jakarta.servlet.ServletContextListener;
import jakarta.servlet.ServletException;
import jakarta.servlet.ServletRegistration;
import jakarta.servlet.MultipartConfigElement;
import jakarta.servlet.annotation.MultipartConfig;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.Part;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;

public class ServletMultipartRegistrationProbe {
    private static String constructors;
    private static String nullConfig;
    private static boolean tight;
    private static boolean failing;
    private static int callbacks;

    @MultipartConfig(maxFileSize = 24, maxRequestSize = 180, fileSizeThreshold = 2)
    public static class Policy {}

    private static ServletRegistration.Dynamic registration(ServletContext context, String name) {
        return (ServletRegistration.Dynamic) context.getServletRegistration(name);
    }

    private static String describe(MultipartConfigElement value) {
        return value.getLocation() + ":" + value.getMaxFileSize() + ":"
                + value.getMaxRequestSize() + ":" + value.getFileSizeThreshold();
    }

    public static class Startup implements ServletContextListener {
        @Override
        public void contextInitialized(ServletContextEvent event) {
            ServletContext context = event.getServletContext();
            MultipartConfigElement defaults = new MultipartConfigElement((String) null);
            MultipartConfigElement explicit = new MultipartConfigElement("chosen", 7L << 40, Long.MAX_VALUE, -7);
            MultipartConfigElement annotated = new MultipartConfigElement(Policy.class.getAnnotation(MultipartConfig.class));
            constructors = describe(defaults) + "|" + describe(explicit) + "|" + describe(annotated);
            try {
                new MultipartConfigElement((MultipartConfig) null);
                constructors += "|null=allowed";
            } catch (NullPointerException expected) {
                constructors += "|null=rejected";
            }

            ServletRegistration.Dynamic file = registration(context, "file");
            file.setMultipartConfig(defaults);
            file.setMultipartConfig(new MultipartConfigElement("", 5, 400, 2));
            registration(context, "request").setMultipartConfig(annotated);
            registration(context, "parameters").setMultipartConfig(defaults);
            registration(context, "location").setMultipartConfig(new MultipartConfigElement(
                    System.getProperty("probe.upload.location"), -1, -1, 1));
            registration(context, "missing-location").setMultipartConfig(new MultipartConfigElement(
                    System.getProperty("probe.upload.location") + "/absent", -1, -1, 1000));
            registration(context, "adaptive").setMultipartConfig(new MultipartConfigElement("") {
                @Override
                public long getMaxFileSize() {
                    callbacks++;
                    if (failing) {
                        throw new IllegalArgumentException("callback");
                    }
                    return tight ? 2 : 64;
                }
            });
            try {
                registration(context, "unset").setMultipartConfig(null);
                nullConfig = "allowed";
            } catch (IllegalArgumentException expected) {
                nullConfig = "rejected";
            }
        }
    }

    public static class Endpoint extends HttpServlet {
        @Override
        protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
            response.setContentType("text/plain;charset=UTF-8");
            if ("late".equals(request.getQueryString())) {
                String late;
                try {
                    registration(getServletContext(), "file").setMultipartConfig(new MultipartConfigElement(""));
                    late = "allowed";
                } catch (IllegalStateException expected) {
                    late = "closed";
                }
                response.getWriter().println("null=" + nullConfig + "|late=" + late);
            } else {
                response.getWriter().println(constructors + "|callbacks=" + callbacks);
            }
        }

        @Override
        protected void doPost(HttpServletRequest request, HttpServletResponse response)
                throws IOException, ServletException {
            response.setContentType("text/plain;charset=UTF-8");
            String name = getServletName();
            if (name.equals("adaptive")) {
                tight = "tight".equals(request.getQueryString());
                failing = "callback-error".equals(request.getQueryString());
            }
            try {
                if (name.equals("parameters")) {
                    response.getWriter().print("parameter=" + request.getParameter("note") + "|");
                }
                Part file = request.getPart("upload");
                String body;
                try (InputStream input = file.getInputStream()) {
                    ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                    byte[] buffer = new byte[12];
                    for (int count; (count = input.read(buffer)) >= 0;) {
                        bytes.write(buffer, 0, count);
                    }
                    body = bytes.toString("UTF-8");
                }
                if (name.equals("location")) {
                    file.write("saved.bin");
                }
                response.getWriter().println(request.getParts().size() + "|" + file.getSubmittedFileName()
                        + "|" + file.getSize() + "|" + body + "|callbacks=" + callbacks);
            } catch (IllegalStateException expected) {
                response.getWriter().println("limit|callbacks=" + callbacks);
            } catch (IllegalArgumentException expected) {
                response.getWriter().println("callback-error|callbacks=" + callbacks);
            } catch (IOException error) {
                if (!name.equals("missing-location")) {
                    throw error;
                }
                response.getWriter().println("missing-location|callbacks=" + callbacks);
            }
        }
    }
}
