import java.io.File;
import java.nio.file.Path;
import java.util.List;
import javax.tools.*;
import static javax.tools.StandardLocation.*;

public class ToolsManifestPathProbe {
    static void checkPaths(StandardJavaFileManager manager) throws Exception {
        for (Path p : manager.getLocationAsPaths(CLASS_PATH))
            System.out.println("root " + p.getFileName());
        var kind = JavaFileObject.Kind.CLASS;
        var selected = manager.getJavaFileForInput(CLASS_PATH, "api.Value", kind);
        System.out.println("provider " + selected.toUri().toString().contains("value%20api.jar"));
        for (var file : manager.list(CLASS_PATH, "api", java.util.Set.of(kind), false)) {
            System.out.println(manager.inferBinaryName(CLASS_PATH, file) + " "
                    + file.toUri().toString().contains("shadow.jar"));
        }
        var fromDirectory = manager.getJavaFileForInput(CLASS_PATH, "extra.More", kind);
        System.out.println(manager.inferBinaryName(CLASS_PATH, fromDirectory));
        var resource = manager.getFileForInput(CLASS_PATH, "api", "marker");
        try (var in = resource.openInputStream()) {
            System.out.println("marker " + in.read());
        }
    }

    public static void main(String[] args) throws Exception {
        var compiler = ToolProvider.getSystemJavaCompiler();
        Path root = Path.of(args[0]);
        Path input = root.resolve("Answer.java");
        String path = root.resolve("first.jar") + File.pathSeparator + root.resolve("shadow.jar");
        try (var manager = compiler.getStandardFileManager(null, null, null)) {
            var first = root.resolve("first.jar");
            manager.setLocationFromPaths(CLASS_PATH, List.of(first, first));
            checkPaths(manager);
            manager.setLocation(CLASS_PATH, List.of(first.toFile()));
            checkPaths(manager);
            manager.setLocationFromPaths(SOURCE_PATH, List.of(first));
            for (Path p : manager.getLocationAsPaths(SOURCE_PATH))
                System.out.println("source " + p.getFileName());
            manager.setLocation(SOURCE_PATH, null);
            var opts = List.of("-proc:none", "-classpath", path, "-d", root.resolve("task").toString());
            if (!compiler.getTask(null, manager, null, opts, null,
                    manager.getJavaFileObjects(input)).call()) throw new AssertionError("task");
            checkPaths(manager);
        }
        if (compiler.run(null, null, null, "-proc:none", "-cp", path,
                "-d", root.resolve("command").toString(), input.toString()) != 0)
            throw new AssertionError("command");
        System.out.println("compiled");
    }
}
