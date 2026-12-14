import java.io.IOException;
import java.io.PrintWriter;
import java.nio.file.*;
import java.util.TreeSet;

// Compare published API JARs with application-loader virtual classfiles.
class JakartaDeclarations extends JavaSeDeclarations {
    public static void main(String[] args) throws IOException {
        Path runtime = Path.of(args[0]);
        if (!Files.isDirectory(runtime.resolve("jakarta"))) throw new IOException("Missing Jakarta declarations");
        try (var missing = new PrintWriter(Files.newBufferedWriter(Path.of(args[1])))) {
            boolean byPackage = Boolean.getBoolean("javawc.byPackage");
            heading(byPackage ? "Package" : "API");
            for (int i = 2; i < args.length; i++) {
                Path jar = Path.of(args[i]);
                String name = jar.getFileName().toString();
                Counts counts = new Counts();
                try (FileSystem fs = FileSystems.newFileSystem(jar)) {
                    Path root = fs.getPath("/");
                    var packages = new TreeSet<String>();
                    try (var paths = Files.walk(root.resolve("jakarta"))) {
                        paths.filter(p -> p.toString().endsWith(".class"))
                            .forEach(p -> packages.add(root.relativize(p.getParent()).toString().replace('/', '.')));
                    }
                    for (String pkg : packages) {
                        Counts part = compare(root, runtime, name, pkg, missing);
                        counts.add(part);
                        if (byPackage && part.types > 0) part.print(pkg);
                    }
                }
                if (counts.types == 0) throw new IOException("No public Jakarta types in " + jar);
                if (!byPackage) counts.print(name);
            }
            if (missing.checkError()) throw new IOException("Failed to write missing declarations");
        }
    }
}
