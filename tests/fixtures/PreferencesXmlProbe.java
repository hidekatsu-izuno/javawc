import java.io.*;
import java.util.*;
import java.util.prefs.*;

public class PreferencesXmlProbe {
    static final String DTD = "<!DOCTYPE preferences SYSTEM 'http://java.sun.com/dtd/preferences.dtd'>";
    static final String BODY = "<root type='user'><map/><node name='merge'><map>"
        + "<entry key='added' value='new'/><entry key='added' value='last'/></map></node></root>";
    static class Input extends ByteArrayInputStream {
        boolean closed;
        Input(byte[] b) { super(b); }
        public void close() { closed = true; }
    }
    static class Broken extends InputStream {
        public int read() throws IOException { throw new IOException("read failed"); }
    }
    static class Slow extends Input {
        Slow(byte[] data) { super(data); }
        public int read(byte[] b, int off, int len) {
            return super.read(b, off, Math.min(1, len));
        }
    }
    static class Output extends ByteArrayOutputStream {
        boolean closed, flushed;
        public void close() { closed = true; }
        public void flush() { flushed = true; }
    }
    static byte[] export(Preferences node, boolean all) throws Exception {
        Output out = new Output();
        if (all) node.exportSubtree(out); else node.exportNode(out);
        System.out.println(out.closed + "/" + out.flushed);
        System.out.print(out.toString("UTF-8"));
        return out.toByteArray();
    }
    static void load(byte[] raw) throws Exception {
        Input in = new Input(raw);
        Preferences.importPreferences(in);
        System.out.println("closed " + in.closed);
    }
    public static void main(String[] args) throws Exception {
        for (Preferences root : new Preferences[]{Preferences.userRoot(), Preferences.systemRoot()}) {
            Preferences parent = root.node("test");
            parent.put("omit", "parent");
            Preferences node = parent.node("a&b");
            node.put("z", "");
            node.put("a\"<", "日本&<>\t\n\r\"'🌳");
            node.node("雪").putInt("id", 42);
            node.node("empty");
            byte[] single = export(node, false);
            byte[] tree = export(node, true);
            parent.removeNode();
            load(single);
            Preferences restored = root.node("test/a&b");
            System.out.println(restored.parent().keys().length + " " + restored.childrenNames().length);
            restored.put("keep", "present");
            load(tree);
            System.out.println(Arrays.toString(restored.childrenNames()) + " "
                + restored.node("雪").getInt("id", 0) + " " + restored.get("keep", "")
                + " " + restored.get("a\"<", "").hashCode());
            try { export(node, true); throw new AssertionError(); }
            catch (IllegalStateException ex) { System.out.println(ex.getMessage()); }
            root.node("test").removeNode();
            export(root, true);
        }
        Preferences p = Preferences.userRoot().node("merge");
        String xml = DTD + "<preferences>" + BODY + "</preferences>";
        for (String bad : new String[]{xml.substring(DTD.length()), xml.replace("preferences.dtd", "other.dtd"),
                xml.replace("<preferences>", "<preferences EXTERNAL_XML_VERSION='2.0'>"),
                xml.replace("</root>", "<node name='bad'/></root>"),
                xml.replace(" value='last'", ""), xml.replace("<map/>", "<extra/>")}) {
            try { load(bad.getBytes("UTF-8")); throw new AssertionError(); }
            catch (InvalidPreferencesFormatException ex) {
                System.out.println("rejected " + p.keys().length + " " + (ex.getCause() != null));
            }
        }
        load(xml.getBytes("UTF-16"));
        System.out.println(p.get("added", "missing"));
        String paths = xml.replace("name='merge'", "name='branch/deep'")
                .replace("</root>", "<node name='sibling'><map><entry key='' value='雪'/></map></node></root>");
        Input split = new Slow(paths.getBytes("UTF-8"));
        Preferences.importPreferences(split);
        System.out.println(split.closed + " " + Preferences.userRoot().nodeExists("branch/deep")
                + " " + Preferences.userRoot().node("sibling").get("", "missing"));
        try { Preferences.importPreferences(new Broken()); throw new AssertionError(); }
        catch (IOException error) { System.out.println(error.getMessage()); }
    }
}
