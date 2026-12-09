import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.Writer;
import java.nio.charset.Charset;
import java.util.Collections;
import javax.tools.DiagnosticCollector;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileObject;
import javax.tools.StandardJavaFileManager;
import javax.tools.StandardLocation;
import javax.tools.ToolProvider;

public class JavaStandardFileManagerProbe {
    public static void main(String[] args) throws IOException {
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        try (StandardJavaFileManager files =
                compiler.getStandardFileManager(null, null, Charset.forName("ISO-8859-1"))) {
            File sourcePath = new File("src/Answer.java");
            JavaFileObject source = files.getJavaFileObjects(sourcePath).iterator().next();
            JavaFileObject same = files.getJavaFileObjects("src/./Answer.java").iterator().next();
            System.out.println(source.getKind() == JavaFileObject.Kind.SOURCE);
            System.out.println(source.toUri().getScheme().equals("file"));
            System.out.println(files.isSameFile(source, same));
            System.out.println(source.getCharContent(false).toString().contains("caf\u00e9"));
            try (InputStream input = source.openInputStream()) {
                System.out.println(input.read() == 'p');
            }
            try {
                files.getJavaFileObjects("src");
                System.out.println(false);
            } catch (IllegalArgumentException expected) {
                System.out.println(true);
            }
            try {
                files.setLocation(StandardLocation.CLASS_OUTPUT, Collections.singleton(new File("missing")));
                System.out.println(false);
            } catch (IOException expected) {
                System.out.println(true);
            }
            files.setLocation(StandardLocation.CLASS_OUTPUT, Collections.singleton(new File("out")));
            files.setLocation(StandardLocation.CLASS_PATH, Collections.singleton(new File("helper.jar")));
            System.out.println(files.hasLocation(StandardLocation.CLASS_OUTPUT));
            System.out.println(files.getLocation(StandardLocation.CLASS_PATH).iterator().next()
                    .getName().equals("helper.jar"));

            JavaFileObject scratch = files.getJavaFileForOutput(StandardLocation.CLASS_OUTPUT,
                    "generated.Scratch", JavaFileObject.Kind.CLASS, source);
            try (OutputStream output = scratch.openOutputStream()) {
                output.write(42);
            }
            try (InputStream input = scratch.openInputStream()) {
                System.out.println(input.read() == 42);
            }
            System.out.println(scratch.delete());
            try (Writer writer = scratch.openWriter()) {
                writer.write("\u00e9");
            }
            try (InputStream input = scratch.openInputStream()) {
                boolean matches = true;
                for (byte expected : "\u00e9".getBytes()) {
                    matches &= input.read() == (expected & 255);
                }
                System.out.println(matches && input.read() == -1);
            }
            System.out.println(scratch.delete());
            System.out.println(compiler.getTask(null, files, null, Collections.singleton("-proc:none"),
                    null, Collections.singleton(source)).call());

            files.setLocation(StandardLocation.CLASS_OUTPUT, null);
            files.setLocation(StandardLocation.CLASS_PATH, Collections.singleton(new File("helper-classes")));
            System.out.println(!files.hasLocation(StandardLocation.CLASS_OUTPUT));
            System.out.println(compiler.getTask(null, files, null, Collections.singleton("-proc:none"),
                    null, files.getJavaFileObjectsFromStrings(Collections.singleton("src/Sibling.java"))).call());

            DiagnosticCollector<JavaFileObject> errors = new DiagnosticCollector<>();
            JavaFileObject absent = files.getJavaFileObjects("src/Absent.java").iterator().next();
            System.out.println(compiler.getTask(null, files, errors, null, null,
                    Collections.singleton(absent)).call());
            System.out.println(errors.getDiagnostics().size() == 1);
        }
    }
}
