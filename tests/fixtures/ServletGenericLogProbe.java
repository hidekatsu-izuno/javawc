package probe;

import jakarta.servlet.ServletConfig;
import jakarta.servlet.ServletContext;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.IOException;
import java.util.Enumeration;

public final class ServletGenericLogProbe extends HttpServlet {
    private int configCalls;
    private int contextCalls;
    private boolean requestName;

    @Override
    public ServletConfig getServletConfig() {
        configCalls++;
        return super.getServletConfig();
    }

    @Override
    public ServletContext getServletContext() {
        contextCalls++;
        return super.getServletContext();
    }

    @Override
    public String getServletName() {
        return requestName ? "custom-name" : super.getServletName();
    }

    @Override
    public void init() {
        log("generic-init");
        log("generic-init-null-cause", null);
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException {
        int initialConfig = configCalls;
        int initialContext = contextCalls;
        String parameter = getInitParameter("mode");
        Enumeration<String> parameters = getInitParameterNames();
        String first = parameters.nextElement();
        getServletContext().log("generic-context-direct");
        try {
            requestName = true;
            log((String) null);
            log("generic-service", new IOException("generic-log-cause"));
        } finally {
            requestName = false;
        }
        response.setContentType("text/plain");
        response.getWriter().print(parameter + "/" + first + "/" + getServletName()
                + "/" + (configCalls - initialConfig) + "/" + (contextCalls - initialContext));
    }
}
