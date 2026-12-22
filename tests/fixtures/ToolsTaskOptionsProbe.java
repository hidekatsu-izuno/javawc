import java.io.File;
import java.nio.file.Path;
import java.util.Iterator;
import java.util.List;
import javax.tools.*;
import static javax.tools.StandardLocation.*;

public class ToolsTaskOptionsProbe {
    static class Manager extends ForwardingJavaFileManager<StandardJavaFileManager> {
        Manager(StandardJavaFileManager fm) { super(fm); }
        @Override public boolean handleOption(String flag, Iterator<String> rest) {
            if (flag.equals("-custom")) {
                System.out.println(rest.next());
                return true;
            }
            return super.handleOption(flag, rest);
        }
    }

    public static void main(String[] args) throws Exception {
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        try (var fm = compiler.getStandardFileManager(null, null, null)) {
            var units = fm.getJavaFileObjects(Path.of(args[0], "Answer.java"));
            fm.setPathFactory((first, more) -> Path.of(args[0], first));
            var options = List.of("-proc:none", "-custom", "option consumed", "--module-path", "api.jar",
                    "--add-modules", "example.api", "--patch-module",
                    "example.api=patch" + File.pathSeparator + "extra.jar", "-d", "out");
            var task = compiler.getTask(null, new Manager(fm), null, options, null, units);
            System.out.println(fm.getLocationAsPaths(CLASS_OUTPUT).iterator().next().getFileName());
            System.out.println(fm.getLocationAsPaths(MODULE_PATH).iterator().next().getFileName());
            System.out.println(fm.getLocationForModule(PATCH_MODULE_PATH, "example.api") != null);
            if (!task.call()) throw new AssertionError("compilation failed");
            System.out.println("compiled");
        }
    }
}
