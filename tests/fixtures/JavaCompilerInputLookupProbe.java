import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.util.Arrays;
import java.util.Collections;
import java.util.EnumSet;
import javax.tools.FileObject;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileManager;
import javax.tools.JavaFileObject;
import javax.tools.StandardJavaFileManager;
import javax.tools.StandardLocation;
import javax.tools.ToolProvider;

public class JavaCompilerInputLookupProbe {
    private static final JavaFileManager.Location CP = StandardLocation.CLASS_PATH;
    private static final JavaFileObject.Kind CLASS = JavaFileObject.Kind.CLASS;

    public static void main(String[] args) throws IOException {
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        try (StandardJavaFileManager files = compiler.getStandardFileManager(null, null, null)) {
            files.setLocation(CP, Arrays.asList(new File("classes"), new File("library.jar")));
            System.out.println(names(files, false));
            System.out.println(names(files, true));
            JavaFileObject disk = files.getJavaFileForInput(CP, "examples.Disk", CLASS);
            JavaFileObject jar = files.getJavaFileForInput(CP, "examples/JarType", CLASS);
            System.out.println(disk.toUri().getScheme());
            System.out.println(jar.toUri().getScheme());
            System.out.println(files.inferBinaryName(CP, disk));
            System.out.println(files.inferBinaryName(CP, jar));
            System.out.println(jar.isNameCompatible("JarType", CLASS));
            System.out.println(files.isSameFile(jar,
                    files.getJavaFileForInput(CP, "examples.JarType", CLASS)));
            System.out.println(readMagic(disk) && readMagic(jar));

            FileObject resource = files.getFileForInput(CP, "examples", "settings.txt");
            System.out.println(resource.getCharContent(false).toString().trim());
            System.out.println(files.getFileForInput(CP, "examples", "dir/note.txt")
                    .getCharContent(false).toString().trim());
            System.out.println(files.getJavaFileForInput(CP, "examples.Missing", CLASS) == null);
            System.out.println(!files.list(CP, "missing", EnumSet.of(CLASS), true).iterator().hasNext());
            try {
                files.getFileForInput(CP, "examples", "../secret.txt");
                System.out.println(false);
            } catch (IllegalArgumentException expected) {
                System.out.println(true);
            }

            JavaFileObject source = files.getJavaFileForInput(CP, "examples.ArchiveSource",
                    JavaFileObject.Kind.SOURCE);
            files.setLocation(StandardLocation.CLASS_OUTPUT, Collections.singleton(new File("out")));
            System.out.println(compiler.getTask(null, files, null, Collections.singleton("-proc:none"),
                    null, Collections.singleton(source)).call());
        }
        if (args.length != 0) {
            archiveViews(compiler);
        }
    }

    private static void archiveViews(JavaCompiler compiler) throws IOException {
        try (StandardJavaFileManager base = compiler.getStandardFileManager(null, null, null);
             StandardJavaFileManager selected = compiler.getStandardFileManager(null, null, null)) {
            base.setLocation(CP, Collections.singleton(new File("multi.jar")));
            System.out.println(versionMarker(base));
            if (compiler.isSupportedOption("--release") == 1) {
                Iterable<String> options = Arrays.asList("-proc:none", "--release", "11");
                compiler.getTask(null, base, null, options, null, null);
                System.out.println(versionMarker(base));
                selected.setLocation(CP, Collections.singleton(new File("selected.jar")));
                compiler.getTask(null, selected, null, options, null, null);
                System.out.println(versionMarker(selected));
            }
        }
    }

    private static String versionMarker(StandardJavaFileManager files) throws IOException {
        return files.getFileForInput(CP, "examples", "version.txt").getCharContent(false).toString().trim();
    }

    private static int names(StandardJavaFileManager files, boolean recurse) throws IOException {
        int seen = 0;
        for (JavaFileObject file : files.list(CP, "examples", EnumSet.of(CLASS), recurse)) {
            String name = files.inferBinaryName(CP, file);
            if (name.equals("examples.Disk")) {
                seen |= 1;
            } else if (name.equals("examples.JarType")) {
                seen |= 2;
            } else if (name.equals("examples.sub.Nested")) {
                seen |= 4;
            } else {
                seen |= 8;
            }
        }
        return seen;
    }

    private static boolean readMagic(FileObject file) throws IOException {
        try (InputStream input = file.openInputStream()) {
            return input.read() == 0xca && input.read() == 0xfe
                    && input.read() == 0xba && input.read() == 0xbe;
        }
    }
}
