import java.io.IOException;
import jakarta.servlet.http.*;
import jakarta.servlet.jsp.*;

public class JspFactoryServlet extends HttpServlet {
    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        response.setContentType("text/plain;charset=UTF-8");
        JspFactory factory = JspFactory.getDefaultFactory();
        JspApplicationContext app = factory.getJspApplicationContext(getServletContext());
        final int[] calls = {0};
        app.addELContextListener(event -> {
            if (event.getELContext() != null) calls[0]++;
        });
        boolean session = request.getParameter("session") != null;
        PageContext page = factory.getPageContext(this, request, response, null, session, 1024, true);
        try {
            JspWriter out = page.getOut();
            out.println(factory.getEngineInfo().getSpecificationVersion());
            out.println(app == factory.getJspApplicationContext(getServletContext()));
            out.println(page.getPage() == this && page.getRequest() == request
                    && page.getResponse() == response && page.getServletConfig() == getServletConfig()
                    && page.getServletContext() == getServletContext());
            out.println(page.getAttribute(PageContext.PAGECONTEXT) == page
                    && page.getAttribute(PageContext.OUT) == out && page.getAttribute(PageContext.PAGE) == this);
            out.println(page.getSession() == request.getSession(false));
            out.println(page.getSession() != null);
            page.setAttribute("key", "request", PageContext.REQUEST_SCOPE);
            page.setAttribute("key", "local");
            out.println(page.findAttribute("key") + "-" + page.getAttributesScope("key"));
            page.setAttribute("key", null);
            out.println(page.findAttribute("key") + "-" + page.getAttributesScope("key"));
            page.removeAttribute("key");
            out.println(page.getAttributesScope("key"));
            try {
                page.getAttribute("key", PageContext.SESSION_SCOPE);
                out.println("session scope");
            } catch (IllegalStateException missing) {
                out.println("no session");
            }
            out.println(page.getELContext() == page.getELContext());
            out.println(calls[0]);
            out.println(app.getExpressionFactory() == app.getExpressionFactory());
            out.println(app.getExpressionFactory().coerceToType("35", Integer.class) + 7);
            for (Throwable failure : new Throwable[]{new IOException(), new IllegalArgumentException(),
                    new Exception(), new JspException("wrapped", new IOException())}) {
                try {
                    page.handlePageException(failure);
                } catch (Throwable caught) {
                    out.println(caught.getClass().getName() + " " + (caught == failure) + " "
                            + (caught.getCause() == failure));
                }
            }
            out.println(out.getBufferSize());
            out.print("buffered");
        } finally {
            factory.releasePageContext(page);
        }
        response.getWriter().print("-released");
    }
}
