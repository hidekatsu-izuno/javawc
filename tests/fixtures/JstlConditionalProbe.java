import jakarta.el.ELContext;
import jakarta.servlet.*;
import jakarta.servlet.http.HttpSession;
import jakarta.servlet.jsp.*;
import jakarta.servlet.jsp.jstl.core.ConditionalTagSupport;
import java.util.Enumeration;

public class JstlConditionalProbe extends ConditionalTagSupport {
    private int calls;
    private boolean fail;

    @Override protected boolean condition() throws JspTagException {
        if (fail) throw new JspTagException("failed");
        return ++calls % 2 == 1;
    }

    public static void main(String[] args) throws JspException {
        JstlConditionalProbe tag = new JstlConditionalProbe();
        System.out.println(tag.doStartTag());
        tag.setVar("test");
        try {
            tag.doStartTag();
        } catch (NullPointerException expected) {
            System.out.println("no page");
        }
        tag.setPageContext(new Page());
        System.out.println(tag.doStartTag());
        for (String scope : new String[]{"Request", "bad", "SESSION", "application", "page"}) {
            tag.setScope(scope);
            System.out.println(tag.doStartTag());
        }
        try {
            tag.setScope(null);
        } catch (NullPointerException expected) {
            System.out.println("null scope");
        }
        tag.fail = true;
        try {
            tag.doStartTag();
        } catch (JspTagException expected) {
            System.out.println(expected.getMessage());
        }
        tag.fail = false;
        tag.setId("old");
        tag.setParent(new JstlConditionalProbe());
        tag.setValue("key", "old");
        tag.setScope("application");
        tag.release();
        System.out.println(tag.getId() == null && tag.getParent() == null && tag.getValue("key") == null);
        System.out.println(tag.doStartTag());
        tag.setVar("reset");
        System.out.println(tag.doStartTag());
        System.out.println(tag.calls);
    }

    static final class Page extends PageContext {
        public void setAttribute(String name, Object value, int scope) {
            System.out.println(name + "/" + scope + "/" + (Boolean) value);
        }
        public void initialize(Servlet s, ServletRequest q, ServletResponse r, String e, boolean session, int size, boolean auto) {}
        public void release() {}
        public HttpSession getSession() { return null; }
        public Object getPage() { return null; }
        public ServletResponse getResponse() { return null; }
        public Exception getException() { return null; }
        public ServletConfig getServletConfig() { return null; }
        public ServletContext getServletContext() { return null; }
        public void forward(String path) {}
        public void include(String path) {}
        public void include(String path, boolean flush) {}
        public void handlePageException(Exception e) {}
        public void handlePageException(Throwable e) {}
        public void setAttribute(String name, Object value) {}
        public Object getAttribute(String name) { return null; }
        public Object getAttribute(String name, int scope) { return null; }
        public Object findAttribute(String name) { return null; }
        public void removeAttribute(String name) {}
        public void removeAttribute(String name, int scope) {}
        public int getAttributesScope(String name) { return 0; }
        public Enumeration<String> getAttributeNamesInScope(int scope) { return null; }
        public JspWriter getOut() { return null; }
        public ELContext getELContext() { return null; }
        public ServletRequest getRequest() { return null; }
    }
}
