import java.io.File;
import java.nio.file.Path;
import java.util.List;
import javax.tools.*;
import static javax.tools.StandardLocation.PATCH_MODULE_PATH;

public class ToolsPatchProbe {
    public static void main(String[] args) throws Exception {
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        try (var fm = compiler.getStandardFileManager(null, null, null)) {
            var parent = PATCH_MODULE_PATH;
            fm.setPathFactory((first, more) -> Path.of(args[0], first));
            System.out.println(fm.isSupportedOption("--patch-module"));
            System.out.println(fm.hasLocation(parent));
            String path = String.join(File.pathSeparator, "dir=one", "library.jar");
            System.out.println(fm.handleOption("--patch-module", List.of("one.mod=" + path).iterator()));
            System.out.println(fm.handleOption("--patch-module=two.mod=library.jar", List.<String>of().iterator()));
            System.out.println(fm.hasLocation(parent));
            for (String bad : List.of("one.mod=second", "bad", "=empty", "empty=")) {
                try {
                    fm.handleOption("--patch-module", List.of(bad).iterator());
                    throw new AssertionError(bad);
                } catch (IllegalArgumentException expected) {
                    System.out.println("rejected " + bad);
                }
            }
            for (var group : fm.listLocationsForModules(parent)) System.out.println(group.size());
            System.out.println(fm.getLocationForModule(parent, "unknown") == null);
            for (String name : List.of("one.mod", "two.mod")) {
                var loc = fm.getLocationForModule(parent, name);
                System.out.println(loc.getName());
                System.out.println(fm.inferModuleName(loc));
                for (var p : fm.getLocationAsPaths(loc)) System.out.println(p.getFileName());
                System.out.println(fm.getFileForInput(loc, "sample", "info.txt").getCharContent(false));
                System.out.println(fm.getFileForInput(loc, "sample", "jar.txt").getCharContent(false));
            }
            try {
                fm.getLocationAsPaths(parent);
                throw new AssertionError();
            } catch (UnsupportedOperationException expected) {
                System.out.println("module name required");
            }
        }
    }
}
