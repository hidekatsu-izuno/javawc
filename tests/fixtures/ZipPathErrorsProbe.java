import java.net.URI;
import java.nio.file.*;
import java.util.*;
import java.io.*;

public class ZipPathErrorsProbe {
    interface Check { void run() throws Exception; }
    static void attempt(String label, Check action) {
        try {
            action.run();
            System.out.println(label + " ok");
        } catch (Throwable e) {
            String detail = "";
            if (e instanceof FileSystemException) {
                FileSystemException failure = (FileSystemException)e;
                String file = failure.getFile();
                if (label.startsWith("uri ") && file != null) file = Paths.get(file).getFileName().toString();
                detail = " " + file + " " + failure.getReason();
            }
            System.out.println(label + " " + e.getClass().getSimpleName() + detail);
        }
    }
    public static void main(String[] args) throws Exception {
        Map<String,String> env = Collections.emptyMap();
        for (String name : new String[]{"missing.zip", "invalid.zip", "invalid.txt"}) {
            Path archive = Paths.get(name);
            URI mount = URI.create("jar:" + archive.toUri());
            attempt("uri " + name, () -> FileSystems.newFileSystem(mount, env).close());
            attempt("path " + name, () -> FileSystems.newFileSystem(archive, (ClassLoader)null).close());
        }
        try (FileSystem fs = FileSystems.newFileSystem(Paths.get("sample files.zip"), (ClassLoader)null)) {
            for (String name : new String[]{"dir", "dir/missing", "/dir/missing", "/"}) {
                Path p = fs.getPath(name);
                attempt("read " + name, () -> Files.newInputStream(p).close());
                attempt("size " + name, () -> Files.size(p));
            }
            for (String name : new String[]{"dir\\hello world","//dir////hello world", "dir/../dir", "dir/", "/"}) {
                Path p = fs.getPath(name);
                System.out.println(p + " " + p.getFileName() + " " + p.normalize() + " " + Files.exists(p));
            }
        }
    }
}
