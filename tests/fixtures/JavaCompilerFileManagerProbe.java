import java.io.ByteArrayOutputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.net.URI;
import java.util.Collections;
import java.util.Iterator;
import java.util.Set;
import javax.tools.DiagnosticCollector;
import javax.tools.FileObject;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileManager;
import javax.tools.JavaFileObject;
import javax.tools.SimpleJavaFileObject;
import javax.tools.StandardLocation;
import javax.tools.ToolProvider;

public class JavaCompilerFileManagerProbe {
    public static void main(String[] args) throws Exception {
        Output output = new Output();
        verify(new MemoryManager(output), output);
    }

    static void verify(JavaFileManager manager, Output output) throws IOException {
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        SimpleJavaFileObject source = new SimpleJavaFileObject(
                URI.create("string:///OutputClass.java"), JavaFileObject.Kind.SOURCE) {
            @Override
            public CharSequence getCharContent(boolean ignoreEncodingErrors) {
                return "package generated; public class OutputClass {"
                        + "public static int value() { return 84 / 2; }}";
            }
        };
        Iterable<JavaFileObject> units = Collections.<JavaFileObject>singletonList(source);
        Iterable<String> options = Collections.singletonList("-proc:none");
        output.sibling = source;
        System.out.println(compiler.getTask(null, manager, null, options, null, units).call());
        System.out.println(output.correctRequest && output.closed);
        byte[] bytes = output.bytes.toByteArray();
        System.out.println(bytes.length > 4 && (bytes[0] & 255) == 202);
        try (FileOutputStream file = new FileOutputStream("OutputClass.class")) {
            file.write(bytes);
        }

        output.closed = false;
        output.fail = true;
        DiagnosticCollector<JavaFileObject> errors = new DiagnosticCollector<>();
        System.out.println(compiler.getTask(null, manager, errors, options, null, units).call());
        System.out.println(output.closed && output.deleted && errors.getDiagnostics().size() == 1);
    }

    static final class Output {
        final ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        JavaFileObject sibling;
        boolean correctRequest;
        boolean closed;
        boolean deleted;
        boolean fail;

        JavaFileObject file(JavaFileManager.Location location, String name,
                JavaFileObject.Kind kind, FileObject source) {
            correctRequest = location == StandardLocation.CLASS_OUTPUT
                    && name.equals("generated.OutputClass")
                    && kind == JavaFileObject.Kind.CLASS && source == sibling;
            return new SimpleJavaFileObject(URI.create("mem:///generated/OutputClass.class"), kind) {
                @Override
                public OutputStream openOutputStream() {
                    return new OutputStream() {
                        @Override
                        public void write(int value) throws IOException {
                            if (fail) {
                                throw new IOException("intentional write failure");
                            }
                            bytes.write(value);
                        }

                        @Override
                        public void close() {
                            closed = true;
                        }
                    };
                }

                @Override
                public boolean delete() {
                    deleted = true;
                    return true;
                }
            };
        }
    }

    static final class MemoryManager implements JavaFileManager {
        final Output output;

        MemoryManager(Output output) { this.output = output; }

        public JavaFileObject getJavaFileForOutput(Location location, String name,
                JavaFileObject.Kind kind, FileObject sibling) {
            return output.file(location, name, kind, sibling);
        }

        public void flush() {}
        public void close() {}
        public int isSupportedOption(String option) { return -1; }
        public ClassLoader getClassLoader(Location location) { return null; }
        public Iterable<JavaFileObject> list(Location location, String name,
                Set<JavaFileObject.Kind> kinds, boolean recurse) { return Collections.emptyList(); }
        public String inferBinaryName(Location location, JavaFileObject file) { return null; }
        public boolean isSameFile(FileObject first, FileObject second) { return first == second; }
        public boolean handleOption(String option, Iterator<String> args) { return false; }
        public boolean hasLocation(Location location) { return location == StandardLocation.CLASS_OUTPUT; }
        public JavaFileObject getJavaFileForInput(Location location, String name,
                JavaFileObject.Kind kind) { return null; }
        public FileObject getFileForInput(Location location, String name, String file) { return null; }
        public FileObject getFileForOutput(Location location, String name, String file,
                FileObject sibling) { return null; }
    }
}
