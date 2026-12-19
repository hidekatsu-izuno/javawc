import jakarta.servlet.jsp.tagext.*;
import java.io.ByteArrayInputStream;
import java.io.InputStream;
import java.util.HashMap;
import java.util.Map;

public class JspTagInfoProbe {
    static class Extra extends TagExtraInfo {
        public boolean isValid(TagData data) { return data.getId() == null; }
        public ValidationMessage[] validate(TagData data) {
            return new ValidationMessage[]{new ValidationMessage(data.getId(), "invalid")};
        }
        public VariableInfo[] getVariableInfo(TagData data) {
            return new VariableInfo[]{new VariableInfo(data.getId(), "String", true, VariableInfo.AT_END)};
        }
    }

    public static void main(String[] args) throws Exception {
        TagData data = new TagData(new Object[][]{{"id", "item"}});
        TagInfo basic = new TagInfo("tag", "Handler", "empty", "info", null, null, null);
        System.out.println(basic.getTagName() + "/" + basic.getTagClassName() + "/"
                + basic.getBodyContent() + "/" + basic.getInfoString());
        System.out.println(basic.isValid(data) && basic.validate(data) == null
                && basic.getVariableInfo(data) == null && basic.getTagVariableInfos() == null);
        Extra extra = new Extra();
        basic.setTagExtraInfo(extra);
        System.out.println(extra.getTagInfo() == null && basic.getTagExtraInfo() == extra);
        TagVariableInfo v = new TagVariableInfo(null, "id", "String", false, VariableInfo.AT_BEGIN);
        System.out.println(v.getNameGiven() + "/" + v.getNameFromAttribute() + "/"
                + v.getClassName() + "/" + v.getDeclare() + "/" + v.getScope());
        TagVariableInfo[] vars = {v};
        TagAttributeInfo[] attrs = {};
        TagInfo display = new TagInfo("t", "C", "JSP", "", null, extra, attrs, "title", "s", "l", vars);
        System.out.println(display.getDisplayName() + display.getSmallIcon() + display.getLargeIcon());
        System.out.println(display.getAttributes() == attrs && display.getTagVariableInfos() == vars
                && extra.getTagInfo() == display && !display.hasDynamicAttributes());
        TagInfo info = new TagInfo("t", "C", "JSP", "", null, extra, attrs, null, null, null, vars, true);
        System.out.println(info.hasDynamicAttributes() && extra.getTagInfo() == info && !info.isValid(data));
        ValidationMessage m = info.validate(data)[0];
        System.out.println(m.getId() + "/" + m.getMessage());
        VariableInfo var = info.getVariableInfo(data)[0];
        System.out.println(var.getVarName() + "/" + var.getClassName() + "/" + var.getDeclare() + "/" + var.getScope());
        FunctionInfo fn = new FunctionInfo("f", "Functions", "int f()");
        System.out.println(fn.getName() + "/" + fn.getFunctionClass() + "/" + fn.getFunctionSignature());
        TagFileInfo file = new TagFileInfo("f", "/f.tag", info);
        System.out.println(file.getName() + file.getPath() + (file.getTagInfo() == info));
        TagLibraryValidator validator = new TagLibraryValidator() {};
        Map<String,Object> params = new HashMap<>();
        validator.setInitParameters(params);
        PageData page = new PageData() {
            public InputStream getInputStream() { return new ByteArrayInputStream(new byte[]{42}); }
        };
        System.out.println(page.getInputStream().read());
        System.out.println(validator.validate("p", "urn:test", page) == null);
        validator.release();
        System.out.println(validator.getInitParameters() == params);
        System.out.println(TagInfo.class.getField("BODY_CONTENT_EMPTY").get(null));
        System.out.println(VariableInfo.class.getField("NESTED").getInt(null));
    }
}
