import java.io.File;
import java.io.InputStream;
import java.util.Arrays;
import java.util.Collections;
import javax.tools.*;
import static javax.tools.StandardLocation.*;

public class ToolsManifestPath8Probe {
    static void checkPaths(StandardJavaFileManager manager) throws Exception {
        for (File file : manager.getLocation(CLASS_PATH))
            System.out.println("root " + file.getName());
        JavaFileObject.Kind kind = JavaFileObject.Kind.CLASS;
        JavaFileObject selected = manager.getJavaFileForInput(CLASS_PATH, "api.Value", kind);
        System.out.println(manager.inferBinaryName(CLASS_PATH, selected));
        for (JavaFileObject file : manager.list(CLASS_PATH, "api", Collections.singleton(kind), false))
            System.out.println(manager.inferBinaryName(CLASS_PATH, file) + " "
                    + file.toUri().toString().contains("shadow.jar"));
        JavaFileObject extra = manager.getJavaFileForInput(CLASS_PATH, "extra.More", kind);
        System.out.println(manager.inferBinaryName(CLASS_PATH, extra));
        try (InputStream in = manager.getFileForInput(CLASS_PATH, "api", "marker").openInputStream()) {
            System.out.println("marker " + in.read());
        }
    }

    public static void main(String[] args) throws Exception {
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        File root = new File(args[0]);
        File input = new File(root, "Answer.java");
        File first = new File(root, "first.jar");
        String path = first + File.pathSeparator + new File(root, "shadow.jar");
        try (StandardJavaFileManager manager = compiler.getStandardFileManager(null, null, null)) {
            manager.setLocation(CLASS_PATH, Arrays.asList(first, first));
            checkPaths(manager);
            manager.setLocation(SOURCE_PATH, Collections.singleton(first));
            for (File file : manager.getLocation(SOURCE_PATH))
                System.out.println("source " + file.getName());
            manager.setLocation(SOURCE_PATH, null);
            manager.setLocation(CLASS_OUTPUT, Collections.singleton(new File(root, "cached")));
            if (!compiler.getTask(null, manager, null,
                    Arrays.asList("-proc:none", "-classpath", new File(root, "shadow.jar").toString(),
                            "-d", new File(root, "task").toString()),
                    null, manager.getJavaFileObjects(input)).call()) throw new AssertionError("cached");
            System.out.println("cached output " + manager.getLocation(CLASS_OUTPUT).iterator().next().getName());
            checkPaths(manager);
        }
        try (StandardJavaFileManager manager = compiler.getStandardFileManager(null, null, null)) {
            if (!compiler.getTask(null, manager, null,
                    Arrays.asList("-proc:none", "-classpath", path, "-d", new File(root, "task").toString()),
                    null, manager.getJavaFileObjects(input)).call()) throw new AssertionError("task");
            checkPaths(manager);
        }
        if (compiler.run(null, null, null, "-proc:none", "-cp", path,
                "-d", new File(root, "command").toString(), input.toString()) != 0)
            throw new AssertionError("command");
        System.out.println("compiled");
    }
}
