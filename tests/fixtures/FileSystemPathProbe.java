import java.io.IOException;
import java.net.URI;
import java.nio.file.*;
import java.util.Map;

public class FileSystemPathProbe {
    static final Path input = Paths.get("content.txt");
    static final ClassLoader loader = FileSystemPathProbe.class.getClassLoader();
    static String mode;
    static Map<String, ?> expected;
    static String log;

    public static class First extends FileSystemsProbe.ExtraProvider {
        public String getScheme() { return "probe-one"; }
        public FileSystem newFileSystem(Path path, Map<String, ?> env) throws IOException {
            log += "1";
            if (path != input) throw new AssertionError();
            if ("error".equals(mode)) throw new IOException("provider failure");
            throw new UnsupportedOperationException();
        }
    }

    public static class Second extends FileSystemsProbe.ExtraProvider {
        public String getScheme() { return "probe-two"; }
        public FileSystem newFileSystem(Path path, Map<String, ?> env) {
            log += "2";
            if (!"open".equals(mode)) throw new UnsupportedOperationException();
            return accept(env);
        }
    }

    // Duplicate scheme excludes this provider from installedProviders().
    // An explicit class loader should still be able to locate it.
    public static class Fallback extends Second {
        public String getScheme() { return "PROBE-TWO"; }
        public FileSystem newFileSystem(URI uri, Map<String, ?> env) {
            return FileSystems.getDefault();
        }
        public FileSystem newFileSystem(Path path, Map<String, ?> env) {
            log += "3";
            if (!"retry".equals(mode)) throw new UnsupportedOperationException();
            return accept(env);
        }
    }

    static FileSystem accept(Map<String, ?> env) {
        if (expected != null) {
            if (env != expected) throw new AssertionError("environment copied");
        } else {
            if (!env.isEmpty()) throw new AssertionError("expected empty map");
            try {
                env.put("x", null);
                throw new AssertionError("mutable");
            } catch (UnsupportedOperationException ok) {}
        }
        return FileSystems.getDefault();
    }

    static void check(FileSystem result) {
        if (result != FileSystems.getDefault()) throw new AssertionError();
        System.out.println(mode + "/" + log);
        log = "";
    }

    public static void main(String[] args) throws Exception {
        int overloads = 0;
        for (java.lang.reflect.Method m : FileSystems.class.getDeclaredMethods()) {
            if (m.getName().equals("newFileSystem") && m.getParameterTypes()[0] == Path.class) {
                if (m.getExceptionTypes().length != 1 || m.getExceptionTypes()[0] != IOException.class)
                    throw new AssertionError(m);
                overloads++;
            }
        }
        System.out.println("overloads=" + overloads);
        log = "";
        mode = "open";
        check(FileSystems.newFileSystem(input, (ClassLoader)null));
        mode = "retry";
        check(FileSystems.newFileSystem(input, loader));
        mode = "error";
        try {
            FileSystems.newFileSystem(input, loader);
            throw new AssertionError();
        } catch (IOException e) {
            System.out.println(e.getMessage() + "/" + log);
            log = "";
        }
        mode = "none";
        try {
            FileSystems.newFileSystem(input, (ClassLoader)null);
            throw new AssertionError();
        } catch (ProviderNotFoundException e) {
            System.out.println(e.getMessage() + "/" + log);
            log = "";
        }
        try {
            FileSystems.newFileSystem((Path)null, loader);
            throw new AssertionError();
        } catch (NullPointerException e) {
            System.out.println("null/" + log);
        }
        // URI lookup still selects by scheme.
        URI uri = URI.create("probe-two:/file");
        System.out.println(FileSystems.getFileSystem(uri) == FileSystems.getDefault());
        try {
            FileSystem fs = FileSystems.newFileSystem(uri, java.util.Collections.emptyMap(), loader);
            System.out.println("URI retry/" + (fs == FileSystems.getDefault()));
        } catch (UnsupportedOperationException e) {
            System.out.println("URI unsupported");
        }
    }
}
