import jakarta.servlet.jsp.tagext.TagAttributeInfo;

public class JspTagAttributeProbe {
    static void show(TagAttributeInfo a) {
        System.out.println(a.getName() + "/" + a.getTypeName() + "/" + a.isRequired()
            + "/" + a.canBeRequestTime() + "/" + a.isFragment() + "/" + a.getDescription()
            + "/" + a.isDeferredValue() + "/" + a.isDeferredMethod()
            + "/" + a.getExpectedTypeName() + "/" + a.getMethodSignature());
        System.out.println("[" + a.toString() + "]");
    }

    public static void main(String[] args) throws Exception {
        TagAttributeInfo basic = new TagAttributeInfo("ID", true, null, false);
        TagAttributeInfo id = new TagAttributeInfo("id", false, "java.lang.String", true, true);
        TagAttributeInfo full = new TagAttributeInfo("id", true, "custom", false, false,
                "description", true, false, "java.lang.Integer", "void run()");
        show(basic);
        show(id);
        show(full);
        System.out.println(TagAttributeInfo.class.getField("ID").get(null));
        System.out.println(TagAttributeInfo.getIdAttribute(new TagAttributeInfo[]{basic, id, full, null}) == id);
        System.out.println(TagAttributeInfo.getIdAttribute(new TagAttributeInfo[]{basic}) == null);
        System.out.println(TagAttributeInfo.getIdAttribute(new TagAttributeInfo[0]) == null);
        for (TagAttributeInfo[] attrs : new TagAttributeInfo[][]{
                null, {null}, {new TagAttributeInfo(null, true, null, true)}}) {
            try {
                TagAttributeInfo.getIdAttribute(attrs);
                throw new AssertionError();
            } catch (NullPointerException expected) {
                System.out.println("null");
            }
        }
    }
}
