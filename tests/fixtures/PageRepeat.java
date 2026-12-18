package fixture;

import jakarta.servlet.ServletException;
import jakarta.servlet.jsp.JspException;
import jakarta.servlet.jsp.JspWriter;
import jakarta.servlet.jsp.PageContext;
import jakarta.servlet.jsp.SkipPageException;
import jakarta.servlet.jsp.tagext.BodyContent;
import jakarta.servlet.jsp.tagext.DynamicAttributes;
import jakarta.servlet.jsp.tagext.JspFragment;
import jakarta.servlet.jsp.tagext.SimpleTagSupport;
import java.io.IOException;
import java.io.StringWriter;

public final class PageRepeat extends SimpleTagSupport implements DynamicAttributes {
    private String attrs = "";
    public void setDynamicAttribute(String uri, String name, Object value) {
        attrs += "[" + uri + ":" + name + "=" + value + "/" + (value instanceof Number) + "]";
    }
    private boolean stop;
    private boolean skip;
    private JspFragment header;
    public void setHeader(JspFragment value) { header = value; }
    public void setSkip(boolean value) { skip = value; }
    public void setStop(boolean value) { stop = value; }
    public void doTag() throws JspException, IOException {
        if (!skip && header != null) { header.invoke(null); header.invoke(null); }
        if (!attrs.isEmpty()) getJspContext().getOut().print(attrs);
        PageContext page = (PageContext) getJspContext();
        if (page.getRequest().getParameter("fragment") != null) {
            JspWriter saved = page.getOut();
            try {
                getJspBody().invoke("null".equals(page.getRequest().getParameter("fragment")) ? null : new StringWriter());
            } catch (SkipPageException stopped) {
                throw stopped;
            } catch (JspException failure) {
                saved.print("restored=" + (saved == page.getOut()));
                for (Throwable ex = failure; ex != null; ex = ex.getCause()) saved.print("/" + ex.getClass().getName());
            }
            return;
        }
        if (page.getRequest().getParameter("writers") != null) {
            JspWriter outer = page.getOut();
            BodyContent body = page.pushBody();
            body.print("first");
            String first = body.getString();
            body.clearBody();
            body.println(42);
            StringWriter copy = new StringWriter();
            body.writeOut(copy);
            StringWriter destination = new StringWriter();
            JspWriter nested = page.pushBody(destination);
            nested.write("inner");
            boolean nestedOut = nested == page.getOut() && nested == page.getAttribute(PageContext.OUT);
            boolean popped = page.popBody() == body && page.popBody() == outer;
            outer.print(first + "/" + copy + "/" + body.getString() + "/" + body.getReader().read());
            outer.print(":" + body.getBufferSize() + ":" + body.getRemaining() + ":" + body.isAutoFlush());
            outer.print(":" + (body.getEnclosingWriter() == outer) + ":" + (nested instanceof BodyContent));
            outer.print(":" + nested.getBufferSize() + ":" + nested.getRemaining() + ":" + nested.isAutoFlush());
            if ("more".equals(page.getRequest().getParameter("writers"))) {
                body.clearBody();
                body.write("z".repeat(513));
                outer.print(":" + body.getBufferSize() + ":" + body.getRemaining());
                body.write("z".repeat(1700));
                outer.print(":" + body.getBufferSize() + ":" + body.getRemaining());
                BodyContent redirected = (BodyContent) nested;
                outer.print(":" + redirected.getString() + ":" + redirected.getReader());
                try { nested.clear(); outer.print(":clear"); } catch (IOException e) { outer.print(":failed"); }
                try { nested.flush(); outer.print(":flush"); } catch (IOException e) { outer.print(":failed"); }
            }
            outer.print(":" + nestedOut + ":" + popped + ":" + destination);
            return;
        }
        String dispatch = page.getRequest().getParameter("dispatch");
        if (dispatch != null) {
            try {
                String path = "/WEB-INF/writerChild.jsp";
                if ("forward".equals(dispatch)) {
                    page.forward(path);
                    throw new SkipPageException();
                }
                if ("default".equals(dispatch)) page.include(path);
                else page.include(path, Boolean.parseBoolean(dispatch));
                page.getOut().print(page.getResponse().isCommitted());
            } catch (ServletException ex) {
                throw new JspException(ex);
            }
        }
        JspFragment body = getJspBody();
        if (!skip && body != null) {
            StringWriter buffer = new StringWriter();
            body.invoke(buffer);
            getJspContext().getOut().print(body.getJspContext() == getJspContext());
            getJspContext().getOut().print("[" + buffer + "]");
            body.invoke(null);
        }
        if (stop) throw new SkipPageException("done");
    }
}
