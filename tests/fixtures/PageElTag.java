package fixture;

import jakarta.servlet.jsp.JspWriter;
import jakarta.servlet.jsp.PageContext;
import jakarta.servlet.jsp.tagext.SimpleTagSupport;
import java.io.IOException;

public final class PageElTag extends SimpleTagSupport implements jakarta.servlet.jsp.tagext.JspIdConsumer {
    private String jspId;

    @Override public void setJspId(String id) { jspId = id; }

    @Override
    public void doTag() throws IOException {
        PageContext page = (PageContext) getJspContext();
        jakarta.el.ELContext el = page.getELContext();
        jakarta.el.ELResolver resolver = el.getELResolver();
        JspWriter out = page.getOut();
        Object previous = page.getAttribute("previousId");
        out.print("id:" + (jspId != null && !jspId.isEmpty() && !jspId.equals(previous)) + "|");
        page.setAttribute("previousId", jspId);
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
        var implicit = new jakarta.servlet.jsp.el.ImplicitObjectELResolver();
        var scoped = new jakarta.servlet.jsp.el.ScopedAttributeELResolver();
        out.print("|explicit:" + (implicit.getValue(el, null, "pageContext") == page));
        out.print(":" + ((java.util.Map<?,?>) implicit.getValue(el, null, "requestScope")).get("score"));
        scoped.setValue(el, null, "score", 29);
        out.print(":" + scoped.getValue(el, null, "score") + ":" + page.getAttribute("score", PageContext.REQUEST_SCOPE));
        el.setPropertyResolved(false);
        out.print(":" + scoped.getValue(el, null, "noSuchAttribute") + ":" + el.isPropertyResolved());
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
