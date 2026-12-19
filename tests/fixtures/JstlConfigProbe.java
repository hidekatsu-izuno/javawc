package fixture;

import jakarta.servlet.ServletContext;
import jakarta.servlet.ServletRequest;
import jakarta.servlet.http.HttpSession;
import jakarta.servlet.jsp.JspWriter;
import jakarta.servlet.jsp.PageContext;
import jakarta.servlet.jsp.jstl.core.Config;
import jakarta.servlet.jsp.tagext.SimpleTagSupport;
import java.io.IOException;

// Invoke from a session-enabled JSP so all four attribute stores are live.
public final class JstlConfigProbe extends SimpleTagSupport {
    @Override
    public void doTag() throws IOException {
        PageContext page = (PageContext) getJspContext();
        ServletRequest request = page.getRequest();
        HttpSession session = page.getSession();
        ServletContext app = page.getServletContext();
        JspWriter out = page.getOut();
        String key = "fixture.jstl.config";
        Config.set(app, key, "application");
        Config.set(session, key, "session");
        Config.set(request, key, "request");
        Config.set(page, key, "page", PageContext.PAGE_SCOPE);
        out.print("config:" + page.getAttribute(key + ".page") + "/"
                + request.getAttribute(key + ".request") + "/"
                + session.getAttribute(key + ".session") + "/"
                + app.getAttribute(key + ".application"));
        for (int scope = 1; scope <= 4; scope++) {
            out.print("|" + Config.get(page, key, scope) + ":" + Config.find(page, key));
            Config.remove(page, key, scope);
        }
        out.print("|empty:" + Config.find(page, key));
        Config.set(page, key, 2, PageContext.REQUEST_SCOPE);
        Config.set(page, key, 3, PageContext.SESSION_SCOPE);
        Config.set(page, key, 4, PageContext.APPLICATION_SCOPE);
        out.print("|direct:" + Config.get(request, key) + ":" + Config.get(session, key)
                + ":" + Config.get(app, key));
        Config.remove(request, key);
        Config.remove(session, key);
        Config.remove(app, key);
        out.print("|empty:" + Config.find(page, key));
        Config.set(request, null, "null key");
        out.print("|null:" + Config.get(request, null) + ":" + Config.get((HttpSession) null, key));
        Config.remove(request, null);
        try {
            Config.get(page, key, 0);
        } catch (IllegalArgumentException invalid) {
            out.print("|bad:" + invalid.getMessage());
        }
    }
}
