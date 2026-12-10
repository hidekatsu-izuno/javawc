import java.io.IOException;
import java.io.PrintWriter;
import java.util.Collections;
import java.util.Enumeration;

import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet("/headers")
public class ServletRequestHeaderProbe extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest original, HttpServletResponse response) throws IOException {
        HttpServletRequest request = "wrapper".equals(original.getQueryString())
                ? new HttpServletRequestWrapper(original) : original;
        response.setContentType("text/plain; charset=UTF-8");
        PrintWriter out = response.getWriter();
        Enumeration<String> names = request.getHeaderNames();
        int values = 0;
        int numbers = 0;
        int dates = 0;
        while (names.hasMoreElements()) {
            String name = names.nextElement();
            if (name.equalsIgnoreCase("x-probe-values")) values++;
            if (name.equalsIgnoreCase("x-probe-number")) numbers++;
            if (name.equalsIgnoreCase("x-probe-date")) dates++;
        }
        out.println(values + ":" + numbers + ":" + dates);
        out.println(request.getHeader("X-PROBE-VALUES"));
        out.println(Collections.list(request.getHeaders("x-PrObE-vAlUeS")));
        out.println(Collections.list(request.getHeaders("x-missing")));
        out.println(Collections.list(request.getHeaders(null)));
        try {
            out.println(request.getIntHeader("X-Probe-Number"));
        } catch (NumberFormatException e) {
            out.println("NumberFormatException: " + e.getMessage());
        }
        try {
            out.println(request.getDateHeader("X-Probe-Date"));
        } catch (IllegalArgumentException e) {
            out.println("IllegalArgumentException: " + e.getMessage());
        }
    }
}
