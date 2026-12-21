import java.io.*;
import java.net.URI;
import java.util.*;
import javax.tools.*;
import static javax.tools.JavaFileObject.Kind.*;
import static javax.tools.StandardLocation.*;

public class ForwardingToolsProbe {
    static class Source extends SimpleJavaFileObject {
        Source() { super(URI.create("mem:///demo/A.java"), SOURCE); }
        public CharSequence getCharContent(boolean ignore) { return "class A {}"; }
        public long getLastModified() { return 5; }
        public boolean delete() { return true; }
    }
    static class Wrap extends ForwardingJavaFileObject<Source> {
        Wrap(Source source) { super(source); }
        Source original() { return fileObject; }
    }
    static class Basic extends ForwardingFileObject<FileObject> {
        Basic(FileObject source) { super(source); }
    }
    static class Delegate extends ForwardingJavaFileManager<JavaFileManager> {
        Delegate(JavaFileManager manager) { super(manager); }
        JavaFileManager original() { return fileManager; }
    }
    static class Capture extends Delegate {
        Capture(JavaFileManager manager) { super(manager); }
        public JavaFileObject getJavaFileForOutput(Location location, String name,
                                                   JavaFileObject.Kind kind, FileObject sibling) {
            return (JavaFileObject) sibling;
        }
        public FileObject getFileForOutput(Location location, String pkg, String name, FileObject sibling) {
            return sibling;
        }
    }
    static class Multiple extends Delegate {
        Multiple(JavaFileManager manager) { super(manager); }
        public FileObject getFileForOutputForOriginatingFiles(Location l, String p, String n, FileObject... f) {
            return f[1];
        }
    }
    public static void main(String[] args) throws Exception {
        Source src = new Source();
        Wrap w = new Wrap(src);
        Basic basic = new Basic(w);
        if (w.original() != src || w.getKind() != SOURCE || !w.isNameCompatible("A", SOURCE)
                || w.getNestingKind() != null || w.getAccessLevel() != null
                || !basic.toUri().equals(src.toUri()) || basic.getLastModified() != 5
                || !basic.delete()) throw new AssertionError();
        System.out.println(basic.getName() + " " + basic.getCharContent(false));
        try { new Basic(null); throw new AssertionError(); }
        catch (NullPointerException ok) { System.out.println("null file"); }
        try { new Delegate(null); throw new AssertionError(); }
        catch (NullPointerException ok) { System.out.println("null manager"); }
        try (var standard = ToolProvider.getSystemJavaCompiler().getStandardFileManager(null, null, null)) {
            var wrapper = new Delegate(standard);
            if (wrapper.original() != standard) throw new AssertionError();
            wrapper.flush();
            var capture = new Capture(wrapper);
            if (capture.getFileForOutputForOriginatingFiles(CLASS_OUTPUT, "", "x", src, w) != src
                    || capture.getJavaFileForOutputForOriginatingFiles(CLASS_OUTPUT, "X", CLASS, src, w) != src
                    || capture.getFileForOutputForOriginatingFiles(CLASS_OUTPUT, "", "x") != null
                    || capture.getJavaFileForOutputForOriginatingFiles(CLASS_OUTPUT, "X", CLASS, (FileObject[])null) != null
                    || new Delegate(new Multiple(wrapper)).getFileForOutputForOriginatingFiles(CLASS_OUTPUT, "", "x", src, w) != w)
                throw new AssertionError();
            System.out.println("sibling and delegate");
            try {
                wrapper.getFileForOutput(CLASS_OUTPUT, "", "../bad", null);
                throw new AssertionError();
            } catch (IllegalArgumentException ok) { System.out.println("invalid path"); }
        }
    }
}
