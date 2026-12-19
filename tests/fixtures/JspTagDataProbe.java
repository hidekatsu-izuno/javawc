import jakarta.servlet.jsp.tagext.TagData;
import jakarta.servlet.jsp.tagext.TagExtraInfo;
import jakarta.servlet.jsp.tagext.ValidationMessage;
import java.util.Enumeration;
import java.util.Hashtable;

public class JspTagDataProbe {
    static final class Default extends TagExtraInfo {}

    static final class Required extends TagExtraInfo {
        @Override public boolean isValid(TagData data) {
            return data.getAttribute("required") != null;
        }
    }

    static final class Custom extends TagData {
        Custom() { super((Object[][]) null); }
        @Override public String getAttributeString(String key) { return "custom-" + key; }
    }

    public static void main(String[] args) throws Exception {
        Object marker = TagData.REQUEST_TIME_VALUE;
        System.out.println(marker.getClass() == Object.class);
        System.out.println(TagData.class.getField("REQUEST_TIME_VALUE").get(null) == marker);
        TagData data = new TagData(new Object[][]{
            {"id", "first"}, {"id", "second"}, {"expr", marker}
        });
        System.out.println(data.getId());
        System.out.println(data.getAttributeString("missing") == null);
        System.out.println(data.getAttribute("expr") == marker);
        try {
            data.getAttributeString("expr");
        } catch (ClassCastException expected) {
            System.out.println("dynamic");
        }
        Hashtable<String, Object> map = new Hashtable<>();
        TagData shared = new TagData(map);
        map.put("id", "shared");
        System.out.println(shared.getId());
        shared.setAttribute("id", "updated");
        System.out.println(map.get("id"));
        Enumeration<String> names = shared.getAttributes();
        System.out.println(names.nextElement() + ":" + names.hasMoreElements());
        System.out.println(new Custom().getId());
        System.out.println(new TagData((Object[][]) null).getId() == null);
        try {
            new TagData(new Object[][]{{"bad"}});
        } catch (ArrayIndexOutOfBoundsException expected) {
            System.out.println("short");
        }
        try {
            new TagData(new Object[][]{{marker, "bad"}});
        } catch (ClassCastException expected) {
            System.out.println("key");
        }
        TagExtraInfo defaults = new Default();
        System.out.println(defaults.getVariableInfo(data).length);
        System.out.println(defaults.getVariableInfo(data) == new Default().getVariableInfo(shared));
        System.out.println(defaults.validate(data) == null);
        defaults.setTagInfo(null);
        System.out.println(defaults.getTagInfo() == null);
        TagExtraInfo required = new Required();
        ValidationMessage[] messages = required.validate(data);
        System.out.println(messages.length + ":" + messages[0].getId() + ":" + messages[0].getMessage());
        data.setAttribute("required", marker);
        System.out.println(required.validate(data) == null);
    }
}
