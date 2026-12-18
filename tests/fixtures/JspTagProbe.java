import jakarta.servlet.jsp.JspContext;
import jakarta.servlet.jsp.PageContext;
import jakarta.servlet.jsp.tagext.*;
import java.io.IOException;
import java.io.Writer;
import java.io.StringWriter;

public class JspTagProbe extends SimpleTagSupport {
    interface Marker {}
    static final class Classic extends BodyTagSupport {
        void verifyFields() {
            System.out.println(id);
            System.out.println(pageContext == null && bodyContent == null);
        }
    }
    static final class Parent extends SimpleTagSupport implements Marker {}
    static final class Fragment extends JspFragment {
        public JspContext getJspContext() { return null; }
        public void invoke(Writer out) throws IOException { out.write("fragment"); }
    }

    public static void main(String[] args) throws Exception {
        Parent parent = new Parent();
        SimpleTagSupport middle = new SimpleTagSupport();
        JspTagProbe child = new JspTagProbe();
        middle.setParent(parent);
        child.setParent(middle);
        System.out.println(child.getParent() == middle);
        System.out.println(findAncestorWithClass(child, Parent.class) == parent);
        System.out.println(findAncestorWithClass(child, Marker.class) == parent);
        System.out.println(findAncestorWithClass(child, SimpleTag.class) == middle);
        System.out.println(findAncestorWithClass(child, JspTagProbe.class) == null);
        System.out.println(findAncestorWithClass(child, Object.class) == null);
        System.out.println(findAncestorWithClass(child, null) == null);
        System.out.println(findAncestorWithClass(null, Parent.class) == null);
        Classic classic = new Classic();
        TagSupport outer = new TagSupport();
        classic.setParent(outer);
        classic.setId("classic");
        classic.verifyFields();
        System.out.println(outer.doStartTag());
        System.out.println(classic.doStartTag());
        classic.doInitBody();
        System.out.println(classic.doAfterBody());
        System.out.println(classic.doEndTag());
        System.out.println(TagSupport.findAncestorWithClass(classic, Tag.class) == outer);
        System.out.println(classic.getValues() == null);
        classic.setValue("item", 1);
        classic.setValue("item", 2);
        System.out.println(classic.getValue("item"));
        System.out.println(classic.getValues().nextElement());
        classic.removeValue("item");
        System.out.println(classic.getValues().hasMoreElements());
        classic.setValue("item", 3);
        classic.release();
        System.out.println(classic.getId() == null && classic.getParent() == null);
        System.out.println(classic.getValues() == null && classic.getValue("item") == null);
        TagAdapter adapter = new TagAdapter(middle);
        System.out.println(adapter.getAdaptee() == middle);
        Tag first = adapter.getParent();
        System.out.println(((TagAdapter) first).getAdaptee() == parent);
        middle.setParent(null);
        System.out.println(adapter.getParent() == first);
        middle.setParent(parent);
        child.setParent(adapter);
        System.out.println(findAncestorWithClass(child, SimpleTag.class) == middle);
        System.out.println(findAncestorWithClass(child, Parent.class) == parent);
        SimpleTagSupport root = new SimpleTagSupport();
        TagAdapter noParent = new TagAdapter(root);
        System.out.println(noParent.getParent() == null);
        root.setParent(child);
        System.out.println(noParent.getParent() == null);
        try { new TagAdapter(null); } catch (IllegalArgumentException e) { System.out.println("null"); }
        try { adapter.release(); } catch (UnsupportedOperationException e) { System.out.println(e.getMessage()); }
        try { adapter.doStartTag(); } catch (UnsupportedOperationException e) { System.out.println(e.getMessage()); }
        child.setJspBody(new Fragment());
        StringWriter out = new StringWriter();
        child.getJspBody().invoke(out);
        System.out.println(out);
        child.setJspBody(null);
        System.out.println(child.getJspBody() == null);
        System.out.println(child.getJspContext() == null);
        System.out.println(Tag.class.isAssignableFrom(BodyTag.class));
        System.out.println(BodyTag.class.getField("EVAL_BODY_BUFFERED").getInt(null));
        System.out.println(PageContext.class.getField("PAGE_SCOPE").getInt(null));
        System.out.println(PageContext.class.getField("OUT").get(null));
    }
}
