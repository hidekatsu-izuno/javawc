import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.Arrays;
import java.util.Collections;
import java.util.EnumSet;
import java.util.Set;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileManager.Location;
import javax.tools.JavaFileObject;
import javax.tools.StandardJavaFileManager;
import javax.tools.StandardLocation;
import javax.tools.ToolProvider;

public class JavaCompilerModuleLocationsProbe {
    public static void main(String[] args) throws IOException {
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        try (StandardJavaFileManager manager = compiler.getStandardFileManager(null, null, null)) {
            Location modulePath = StandardLocation.MODULE_PATH;
            manager.setLocationFromPaths(modulePath, Arrays.asList(Paths.get("modules"), Paths.get("direct-classes")));
            Location named = manager.getLocationForModule(modulePath, "sample.named");
            Location auto = manager.getLocationForModule(modulePath, "sample.auto");
            Location derived = manager.getLocationForModule(modulePath, "side.kick");
            Location exploded = manager.getLocationForModule(modulePath, "sample.exploded");
            Location direct = manager.getLocationForModule(modulePath, "sample.direct");
            System.out.println(manager.inferModuleName(named));
            System.out.println(manager.inferModuleName(auto));
            System.out.println(manager.inferModuleName(derived));
            System.out.println(manager.inferModuleName(exploded));
            System.out.println(manager.inferModuleName(direct));
            System.out.println(manager.getLocationForModule(modulePath, "unknown-module") == null);
            System.out.println(named == manager.getLocationForModule(modulePath, "sample.named"));
            System.out.println(!named.isModuleOrientedLocation() && !named.isOutputLocation());
            System.out.println(manager.getLocationAsPaths(named).iterator().next().getFileName());

            int groups = 0;
            int members = 0;
            for (Set<Location> group : manager.listLocationsForModules(modulePath)) {
                groups++;
                members += group.size();
            }
            System.out.println(groups);
            System.out.println(members);
            System.out.println(manager.getFileForInput(named, "example.named", "config.txt")
                    .getCharContent(false).toString().trim());
            JavaFileObject namedClass = manager.getJavaFileForInput(named, "example.named.App", JavaFileObject.Kind.CLASS);
            JavaFileObject moduleInfo = manager.getJavaFileForInput(named, "module-info", JavaFileObject.Kind.CLASS);
            JavaFileObject javaClass = manager.list(exploded, "example.exploded",
                    EnumSet.of(JavaFileObject.Kind.CLASS), false).iterator().next();
            System.out.println(manager.inferBinaryName(exploded, javaClass));
            System.out.println(manager.inferModuleName(manager.getLocationForModule(modulePath, javaClass)));
            try (InputStream input = javaClass.openInputStream()) {
                System.out.println(input.read() == 0xca);
            }

            manager.setLocationForModule(modulePath, "sample.named", Collections.singletonList(Paths.get("override")));
            System.out.println(named == manager.getLocationForModule(modulePath, "sample.named"));
            System.out.println(manager.getFileForInput(named, "example.named", "config.txt")
                    .getCharContent(false).toString().trim());
            manager.setLocationFromPaths(modulePath, Collections.singletonList(Paths.get("direct-classes")));
            System.out.println(manager.getLocationForModule(modulePath, "sample.named") == null);

            Location moduleSourcePath = StandardLocation.MODULE_SOURCE_PATH;
            manager.setLocationFromPaths(moduleSourcePath, Collections.singletonList(Paths.get("sources")));
            Location source = manager.getLocationForModule(moduleSourcePath, "sample.source");
            System.out.println(manager.inferModuleName(source));
            JavaFileObject sourceFile = manager.getJavaFileForInput(source, "example.source.App", JavaFileObject.Kind.SOURCE);
            System.out.println(sourceFile.getCharContent(false).toString().contains("class App"));

            Location classOutput = StandardLocation.CLASS_OUTPUT;
            manager.setLocationFromPaths(classOutput, Collections.singletonList(Paths.get("out")));
            Location output = manager.getLocationForModule(classOutput, "sample.named");
            System.out.println(output.isOutputLocation() && !output.isModuleOrientedLocation());
            System.out.println(manager.inferModuleName(output));
            JavaFileObject file = manager.getJavaFileForOutput(output, "example.named.Scratch", JavaFileObject.Kind.CLASS, null);
            try (OutputStream stream = file.openOutputStream()) {
                stream.write(42);
            }
            try (InputStream stream = manager.getJavaFileForInput(output, "example.named.Scratch", JavaFileObject.Kind.CLASS)
                    .openInputStream()) {
                System.out.println(stream.read());
            }
            copy(namedClass, manager.getJavaFileForOutput(output, "example.named.App", JavaFileObject.Kind.CLASS, null));
            copy(moduleInfo, manager.getJavaFileForOutput(output, "module-info", JavaFileObject.Kind.CLASS, null));
        }
    }

    private static void copy(JavaFileObject from, JavaFileObject to) throws IOException {
        try (InputStream input = from.openInputStream(); OutputStream output = to.openOutputStream()) {
            int value;
            while ((value = input.read()) != -1) {
                output.write(value);
            }
        }
    }
}
