import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.file.Paths;
import java.util.Arrays;
import java.util.Collections;
import javax.tools.DiagnosticCollector;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileObject;
import javax.tools.StandardJavaFileManager;
import javax.tools.StandardLocation;
import javax.tools.ToolProvider;

public class JavaNamedModuleCompileProbe {
    private static final String[] SOURCES = {
        "src/module-info.java", "src/example/app/Api.java", "src/example/app/Entry.java",
        "src/example/impl/Counter.java", "src/example/impl/Factory.java"
    };

    public static void main(String[] args) throws IOException {
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        try (StandardJavaFileManager manager = compiler.getStandardFileManager(null, null, null)) {
            manager.setLocationFromPaths(StandardLocation.MODULE_PATH,
                    Collections.singletonList(Paths.get("dependencies")));
            manager.setLocationFromPaths(StandardLocation.CLASS_OUTPUT,
                    Collections.singletonList(Paths.get("task")));
            System.out.println(compiler.getTask(null, manager, null, Collections.singleton("-proc:none"), null,
                    manager.getJavaFileObjects(SOURCES)).call());

            DiagnosticCollector<JavaFileObject> errors = new DiagnosticCollector<>();
            JavaFileObject bad = manager.getJavaFileObjects("bad/module-info.java").iterator().next();
            System.out.println(compiler.getTask(null, manager, errors, Collections.singleton("-proc:none"),
                    null, Collections.singleton(bad)).call());
            System.out.println(errors.getDiagnostics().get(0).getSource() == bad);
        }

        ByteArrayOutputStream messages = new ByteArrayOutputStream();
        String[] options = { "-proc:none", "--module-path", "dependencies", "-d", "command" };
        String[] invocation = Arrays.copyOf(options, options.length + SOURCES.length);
        System.arraycopy(SOURCES, 0, invocation, options.length, SOURCES.length);
        System.out.println(compiler.run(null, null, messages, invocation));
        System.out.println(messages.size() == 0);

        messages.reset();
        System.out.println(compiler.run(null, null, messages, "--module-path", "dependencies",
                "-d", "unnamed", "unnamed/Extra.java"));
        System.out.println(messages.size() > 0);
        messages.reset();
        System.out.println(compiler.run(null, null, messages, "-p", "dependencies",
                "--add-modules", "support.named", "-d", "unnamed", "unnamed/Extra.java"));
        System.out.println(messages.size() == 0);
    }
}
