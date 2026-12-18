package fixture;

import jakarta.servlet.jsp.JspContext;
import jakarta.servlet.jsp.PageContext;
import jakarta.servlet.jsp.tagext.SimpleTagSupport;
import java.io.IOException;

public final class PageGreeting extends SimpleTagSupport {
    private String text;
    private int number;
    public void setText(String text) { this.text = text; }
    public void setNumber(int number) { this.number = number; }
    public void doTag() throws IOException {
        JspContext ctx = getJspContext();
        if (getParent() instanceof PageRepeat) ctx.getOut().print("nested");
        PageContext page = (PageContext) ctx;
        ctx.getOut().print("[" + text + ":" + number + "]");
        ctx.getOut().print(ctx.getAttribute("seed"));
        ctx.getOut().print(ctx.getAttributesScope("seed"));
        ctx.setAttribute("result", text + "/" + number);
        ctx.setAttribute("trace", page.getRequest().getParameter("q"), PageContext.REQUEST_SCOPE);
        ctx.getOut().print(ctx.findAttribute("trace"));
        ctx.getOut().print(page.getOut() == ctx.getAttribute(PageContext.OUT));
        ctx.getOut().print(getJspBody() == null);
        ctx.removeAttribute("seed", PageContext.PAGE_SCOPE);
    }
}
