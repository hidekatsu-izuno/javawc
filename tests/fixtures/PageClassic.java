package fixture;

import jakarta.servlet.jsp.JspException;
import jakarta.servlet.jsp.tagext.BodyTagSupport;
import jakarta.servlet.jsp.tagext.TagAdapter;
import jakarta.servlet.jsp.tagext.TryCatchFinally;
import java.io.IOException;

public final class PageClassic extends BodyTagSupport implements TryCatchFinally, jakarta.servlet.jsp.tagext.DynamicAttributes {
    public void setDynamicAttribute(String uri, String name, Object value) {
        print("[" + uri + ":" + name + "=" + value + "]");
    }
    private String mode;
    private int count;
    public void setMode(String value) { mode = value; }
    private void print(String text) {
        try { pageContext.getOut().print(text); }
        catch (IOException error) { throw new IllegalStateException(error); }
    }
    public int doStartTag() {
        count = 0;
        print("<" + mode + (getParent() instanceof TagAdapter ? ":simple"
                : getParent() instanceof PageClassic ? ":classic" : "") + ">");
        if ("empty".equals(mode)) return SKIP_BODY;
        if ("direct".equals(mode)) return EVAL_BODY_INCLUDE;
        return EVAL_BODY_BUFFERED;
    }
    public void doInitBody() throws JspException {
        pageContext.setAttribute("step", "one");
        if ("error".equals(mode)) throw new JspException("init");
    }
    public int doAfterBody() throws JspException {
        if ("direct".equals(mode)) return SKIP_BODY;
        try { getPreviousOut().print("[" + getBodyContent().getString() + "]"); }
        catch (IOException error) { throw new JspException(error); }
        getBodyContent().clearBody();
        pageContext.setAttribute("step", "two");
        return ++count == 1 ? EVAL_BODY_AGAIN : SKIP_BODY;
    }
    public int doEndTag() {
        print("end");
        return "stop".equals(mode) ? SKIP_PAGE : EVAL_PAGE;
    }
    public void doCatch(Throwable ex) { print("caught-" + ex.getMessage()); }
    public void doFinally() { print("!"); }
}
