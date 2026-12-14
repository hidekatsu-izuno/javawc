import java.io.IOException;
import java.nio.file.*;
import java.nio.file.spi.FileTypeDetector;

public final class ProbeContentType {
    static int instances;
    static int calls;

    public static class First extends FileTypeDetector {
        public First() { instances++; }

        public String probeContentType(Path file) throws IOException {
            if (file == null) return null;
            String name = file.toString();
            if (name.endsWith(".broken")) throw new IOException("rejected");
            if (name.endsWith(".custom")) return "application/x-primary";
            return null;
        }
    }

    public static class Second extends FileTypeDetector {
        public Second() { instances++; }

        public String probeContentType(Path file) {
            calls++;
            if (file != null && file.toString().endsWith(".override.txt")) return "text/x-custom";
            return null;
        }
    }

    public static void main(String[] args) throws Exception {
        if (args.length > 0) {
            for (String path : args)
                System.out.println(path + "=" + Files.probeContentType(Paths.get(path)));
            return;
        }
        System.out.println(Files.probeContentType(Paths.get("my.custom")));
        System.out.println(instances + ":" + calls);
        System.out.println(Files.probeContentType(Paths.get("my.override.txt")));
        try { Files.probeContentType(Paths.get("throw.broken")); }
        catch (IOException expected) { System.out.println(expected.getMessage()); }
        System.out.println(instances + ":" + calls);

        for (String path : new String[] {"doc.txt", "data.json", "source.java", ".html",
                "deep.dir/archive.tar.gz", "image.PnG", "web.wasm", "no_extension",
                "unknown.javawc_probe_unregistered", "dir.with.ext/file", "test.pdf"}) {
            System.out.println(path + "=" + Files.probeContentType(Paths.get(path)));
        }
        try { Files.probeContentType(null); }
        catch (NullPointerException expected) { System.out.println("null path"); }
        System.out.println(instances + ":" + calls);
    }
}
