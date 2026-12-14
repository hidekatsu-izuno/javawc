import java.io.IOException;

import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletMapping;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet(name = "mapping", urlPatterns = "/mapping/*")
public final class ServletDefaultMappingProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        var output = response.getWriter();
        output.println(describe(request.getHttpServletMapping()));
        output.println(describe(new HttpServletRequestWrapper(request).getHttpServletMapping()));
        try {
            output.println(HttpServletRequest.class.getMethod("getHttpServletMapping").isDefault());
            HttpServletRequest supplied = new ApplicationRequest(request);
            HttpServletMapping first = supplied.getHttpServletMapping();
            HttpServletMapping second = new HttpServletRequestWrapper(supplied).getHttpServletMapping();
            output.println(describe(first));
            output.println(describe(second));
            output.println(first != second);
        } catch (ReflectiveOperationException | RuntimeException exception) {
            output.println(exception.getClass().getName());
        }
    }

    private static String describe(HttpServletMapping mapping) {
        return "[" + mapping.getPattern() + "," + mapping.getMatchValue() + ","
                + mapping.getServletName() + "," + mapping.getMappingMatch() + "]";
    }

    private interface MappingDefault extends HttpServletRequest {
        default HttpServletMapping defaultMapping() {
            return HttpServletRequest.super.getHttpServletMapping();
        }
    }

    private static final class ApplicationRequest extends HttpServletRequestWrapper
            implements MappingDefault {
        ApplicationRequest(HttpServletRequest request) {
            super(request);
        }

        @Override
        public HttpServletMapping getHttpServletMapping() {
            return defaultMapping();
        }
    }
}
