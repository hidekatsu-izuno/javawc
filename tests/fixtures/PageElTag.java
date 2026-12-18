package fixture;

import jakarta.servlet.jsp.JspWriter;
import jakarta.servlet.jsp.PageContext;
import jakarta.servlet.jsp.tagext.SimpleTagSupport;
import java.io.IOException;

public final class PageElTag extends SimpleTagSupport {
    @Override
    public void doTag() throws IOException {
        PageContext page = (PageContext) getJspContext();
        jakarta.el.ELContext el = page.getELContext();
        jakarta.el.ELResolver resolver = el.getELResolver();
        JspWriter out = page.getOut();
        out.print("context:" + (el == page.getELContext()) + ":" +
                (el.getContext(jakarta.servlet.jsp.JspContext.class) == page) + ":" +
                (el.getContext(PageContext.class) == page) + ":" + (el.getLocale() == null));
        out.print("|mappers:" + (el.getVariableMapper() != null) + ":" + (el.getFunctionMapper() != null));
        if (el.getFunctionMapper() != null) {
            out.print(":" + (el.getFunctionMapper().resolveFunction("app", "missing") == null));
        }
        page.setAttribute("score", 17, PageContext.REQUEST_SCOPE);
        out.print("|request:" + resolver.getValue(el, null, "score") + ":" + el.isPropertyResolved());
        resolver.setValue(el, null, "score", 23);
        out.print(":" + page.getAttribute("score", PageContext.REQUEST_SCOPE) + ":" + page.getAttribute("score"));
        out.print("|absent:" + resolver.getValue(el, null, "nothing") + ":" + el.isPropertyResolved());
        resolver.setValue(el, null, "added", "new");
        out.print(":" + page.getAttribute("added") + ":" + resolver.isReadOnly(el, null, "added"));
        out.print("|implicit:" + (resolver.getValue(el, null, "pageContext") == page));
        Object map = resolver.getValue(el, null, "requestScope");
        out.print(":" + resolver.getValue(el, map, "score"));
        out.print(":" + (map == resolver.getValue(el, null, "requestScope")));
        Object parameters = resolver.getValue(el, null, "param");
        out.print("|param:" + resolver.getValue(el, parameters, "el"));
        out.print(":" + resolver.isReadOnly(el, null, "param"));
        out.print(":" + resolver.getType(el, null, "param"));
        try {
            resolver.setValue(el, null, "param", "ignored");
            out.print(":written");
        } catch (jakarta.el.PropertyNotWritableException expected) {
            out.print(":readonly");
        }
        out.print("|variable:" + (el.getVariableMapper() == el.getVariableMapper()) +
                ":" + (el.getVariableMapper().resolveVariable("none") == null));
        out.print("|type:" + resolver.getType(el, null, "score") + ":" + resolver.getType(el, null, "nothing"));
        PageBean bean = new PageBean();
        resolver.setValue(el, bean, "count", 42);
        out.print("|bean:" + resolver.getValue(el, bean, "count") + ":" + bean.getOrder());
    }
}
