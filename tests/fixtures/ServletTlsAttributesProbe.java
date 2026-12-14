import java.io.IOException;
import java.util.ArrayList;
import java.util.Collections;

import jakarta.servlet.ServletException;
import jakarta.servlet.ServletRequestEvent;
import jakarta.servlet.ServletRequestListener;
import jakarta.servlet.annotation.WebListener;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletRequestWrapper;
import jakarta.servlet.http.HttpServletResponse;

@WebServlet(urlPatterns = {"/tls", "/forward", "/async"}, asyncSupported = true)
public final class ServletTlsAttributesProbe extends HttpServlet {
    private static final boolean LEGACY = false;
    private static final String PREFIX = "jakarta.servlet.request.";
    private static final String PROTOCOL = PREFIX + "secure_protocol";
    private static final String CIPHER = PREFIX + "cipher_suite";
    private static final String KEY_SIZE = PREFIX + "key_size";
    private static final String SESSION_ID = PREFIX + "ssl_session_id";
    private static final String CERTIFICATES = PREFIX + "X509Certificate";
    private static final String FIRST_PROTOCOL = "probe.initialProtocol";

    @WebListener
    public static final class InitialAttributes implements ServletRequestListener {
        @Override
        public void requestInitialized(ServletRequestEvent event) {
            var request = event.getServletRequest();
            String key = LEGACY ? CIPHER : PROTOCOL;
            request.setAttribute(FIRST_PROTOCOL, request.getAttribute(key));
        }
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        switch (request.getServletPath()) {
            case "/forward":
                request.getRequestDispatcher("/tls").forward(request, response);
                return;
            case "/async":
                request.startAsync().dispatch("/tls");
                return;
            default:
                break;
        }
        HttpServletRequest wrapper = new HttpServletRequestWrapper(request);
        ArrayList<String> names = Collections.list(wrapper.getAttributeNames());
        String protocol = LEGACY ? null : (String) wrapper.getAttribute(PROTOCOL);
        String cipher = (String) wrapper.getAttribute(CIPHER);
        Integer keySize = (Integer) wrapper.getAttribute(KEY_SIZE);
        String sessionId = (String) wrapper.getAttribute(SESSION_ID);
        response.setContentType("text/plain;charset=UTF-8");
        response.getWriter().println(request.getDispatcherType() + " "
                + request.getProtocol() + " " + request.isSecure());
        response.getWriter().println(protocol + " " + cipher + " " + keySize);
        response.getWriter().println((!LEGACY && names.contains(PROTOCOL)) + " "
                + names.contains(CIPHER) + " " + names.contains(KEY_SIZE) + " "
                + names.contains(SESSION_ID) + " " + (wrapper.getAttribute(CERTIFICATES) == null));
        response.getWriter().println(((LEGACY ? cipher : protocol) == request.getAttribute(FIRST_PROTOCOL)) + " "
                + (sessionId == request.getAttribute(SESSION_ID)));
        response.getWriter().println(sessionId);
    }
}
