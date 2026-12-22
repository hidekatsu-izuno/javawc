import java.io.File;
import java.nio.file.Path;
import java.util.List;
import javax.tools.*;
import static javax.tools.StandardLocation.MODULE_SOURCE_PATH;

public class ToolsSourcesProbe {
    static void show(StandardJavaFileManager fm) throws Exception {
        System.out.println(fm.hasLocation(MODULE_SOURCE_PATH));
        for (var group : fm.listLocationsForModules(MODULE_SOURCE_PATH)) {
            System.out.println("group " + group.size());
        }
        var module = fm.getLocationForModule(MODULE_SOURCE_PATH, "demo.mod");
        System.out.println(module.getName());
        System.out.println(fm.inferModuleName(module));
        for (var path : fm.getLocationAsPaths(module)) System.out.println(path.getFileName());
        var source = fm.getJavaFileForInput(module, "demo.Generated", JavaFileObject.Kind.SOURCE);
        System.out.println(source.getCharContent(false));
        System.out.println(fm.getLocationForModule(MODULE_SOURCE_PATH, "missing.mod") == null);
    }

    static void reject(StandardJavaFileManager fm, String argument) {
        try {
            fm.handleOption("--module-source-path", List.of(argument).iterator());
            throw new AssertionError(argument);
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid option");
        }
    }

    public static void main(String[] args) throws Exception {
        var compiler = ToolProvider.getSystemJavaCompiler();
        String root = args[0];
        try (var fm = compiler.getStandardFileManager(null, null, null)) {
            System.out.println(fm.isSupportedOption("--module-source-path"));
            fm.setPathFactory((first, more) -> Path.of(root, first));
            String dirs = String.join(File.pathSeparator, "main", "generated");
            System.out.println(fm.handleOption("--module-source-path", List.of(dirs).iterator()));
            show(fm);
            for (var path : fm.getLocationAsPaths(MODULE_SOURCE_PATH)) System.out.println(path.getFileName());
            reject(fm, "another");
        }
        try (var fm = compiler.getStandardFileManager(null, null, null)) {
            String pattern = root + "/tree/*/{src,{extra,gen}}";
            System.out.println(fm.handleOption("--module-source-path=" + pattern, List.<String>of().iterator()));
            show(fm);
            try {
                fm.getLocationAsPaths(MODULE_SOURCE_PATH);
                throw new AssertionError();
            } catch (IllegalStateException expected) {
                System.out.println("complex");
            }
            String override = "demo.mod=" + root + "/override";
            System.out.println(fm.handleOption("--module-source-path", List.of(override).iterator()));
            show(fm);
            reject(fm, override);
        }
        try (var fm = compiler.getStandardFileManager(null, null, null)) {
            fm.setLocationFromPaths(MODULE_SOURCE_PATH, List.of(Path.of(root, "main"), Path.of(root, "generated")));
            show(fm);
        }
        try (var fm = compiler.getStandardFileManager(null, null, null)) {
            fm.handleOption("--module-source-path", List.of("demo.mod=" + root + "/override").iterator());
            show(fm);
            fm.handleOption("--module-source-path", List.of(root + "/main").iterator());
            show(fm);
        }
        try (var fm = compiler.getStandardFileManager(null, null, null)) {
            reject(fm, root + "/tree/bad*");
        }
        try (var fm = compiler.getStandardFileManager(null, null, null)) {
            reject(fm, root + "/tree/{src,more");
        }
    }
}
