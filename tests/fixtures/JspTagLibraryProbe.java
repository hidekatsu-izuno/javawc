import jakarta.servlet.jsp.tagext.*;

public class JspTagLibraryProbe extends TagLibraryInfo {
    JspTagLibraryProbe() {
        super("p", "urn:source");
        tlibversion = "1.2";
        jspversion = "4.0";
        shortname = "probe";
        urn = "urn:legacy";
        info = "info";
    }

    public TagLibraryInfo[] getTagLibraryInfos() {
        return new TagLibraryInfo[]{this};
    }

    void probe() {
        System.out.println(getPrefixString() + " " + getURI() + " " + getShortName() + " "
                + getReliableURN() + " " + getInfoString() + " " + getRequiredVersion() + " " + tlibversion);
        System.out.println(getTagLibraryInfos()[0] == this);
        System.out.println(getTag("none") == null && getTagFile("none") == null && getFunction("none") == null);
        tags = new TagInfo[0];
        tagFiles = new TagFileInfo[0];
        functions = new FunctionInfo[0];
        System.out.println(getTag(null) == null && getTagFile(null) == null && getFunction(null) == null);
        TagInfo first = new TagInfo("show", "Example", "empty", "test", this, null, new TagAttributeInfo[0]);
        TagInfo second = new TagInfo("show", "Second", "empty", "more", this, null, new TagAttributeInfo[0]);
        tags = new TagInfo[]{first, second};
        tagFiles = new TagFileInfo[]{new TagFileInfo("a", "/a.tag", first), new TagFileInfo("b", "/b.tag", second)};
        functions = new FunctionInfo[]{new FunctionInfo("a", "Example", "int a()"),
                new FunctionInfo("b", "Example", "int b()")};
        System.out.println(tags == getTags() && tagFiles == getTagFiles() && functions == getFunctions());
        System.out.println(getTag("show") == first && getTag("SHOW") == null && getTag(null) == null);
        getTags()[0] = second;
        System.out.println(getTag("show") == second);
        System.out.println(getTagFile("b") == tagFiles[1] && getFunction("b") == functions[1]);
        System.out.println(getTagFile("c") == null && getFunction("c") == null);
        tags[0] = null;
        try {
            getTag("bad");
        } catch (NullPointerException ex) {
            System.out.println("null tag");
        }
    }

    public static void main(String[] args) {
        new JspTagLibraryProbe().probe();
        JspTagLibraryProbe overridden = new JspTagLibraryProbe() {
            public TagInfo[] getTags() { return new TagInfo[0]; }
            public TagFileInfo[] getTagFiles() { return new TagFileInfo[0]; }
            public FunctionInfo[] getFunctions() { return new FunctionInfo[0]; }
        };
        overridden.tags = new TagInfo[]{null};
        overridden.tagFiles = new TagFileInfo[]{null};
        overridden.functions = new FunctionInfo[]{new FunctionInfo("f", "F", "void f()")};
        System.out.println(overridden.getTag("x") == null && overridden.getTagFile("x") == null
                && overridden.getFunction("f") == overridden.functions[0]);
    }
}
