import java.io.File;
import java.io.FileInputStream;
import java.io.InputStream;
import java.net.URI;
import java.net.URISyntaxException;

public final class FileUriProbe {
    private static final class CallbackFile extends File {
        private final String name;
        private final boolean directory;
        private final StringBuilder calls;

        CallbackFile(String name, boolean directory, StringBuilder calls) {
            super("ignored");
            this.name = name;
            this.directory = directory;
            this.calls = calls;
        }

        @Override
        public File getAbsoluteFile() {
            calls.append("absolute;");
            return this;
        }

        @Override
        public String getPath() {
            calls.append("path;");
            return name;
        }

        @Override
        public boolean isDirectory() {
            calls.append("directory;");
            return directory;
        }
    }

    private static void describe(String label, File file) {
        URI uri = file.toURI();
        System.out.println(label + "=" + uri + "|" + uri.toASCIIString()
                + "|" + uri.getPath().replace("\0", "<NUL>")
                + "|" + uri.getRawAuthority() + "|" + uri.isOpaque());
    }

    private static void construct(String label, URI uri) {
        try {
            File file = new File(uri);
            System.out.println(label + "=" + file.getPath().replace("\0", "<NUL>")
                    + "|" + file.isAbsolute());
        } catch (RuntimeException failure) {
            System.out.println(label + "=" + failure.getClass().getSimpleName()
                    + "|" + failure.getMessage());
        }
    }

    @SuppressWarnings("unchecked")
    private static <E extends Throwable> File raise(Throwable failure) throws E {
        throw (E) failure;
    }

    public static void main(String[] args) throws Exception {
        describe("relative-file", new File("données/a b+%#?.txt"));
        describe("relative-directory", new File("données"));
        describe("absolute-directory", new File(new File("données").getAbsolutePath()));
        describe("dot-segments", new File("données/../données/."));
        describe("cwd", new File(""));
        describe("root", new File("/"));
        describe("missing", new File("missing/"));
        describe("directory-link", new File("alias"));
        describe("regular-link", new File("payload-link"));
        describe("literal-windows-text", new File("C:\\a b\\file.txt"));
        describe("quoted", new File("x[\\] {} \0"));
        try (InputStream contents = new File("données/a b+%#?.txt").toURI().toURL().openStream()) {
            System.out.println("open=" + contents.read() + "|" + contents.read());
        }
        File original = new File("données/a b+%#?.txt");
        File decoded = new File(original.toURI());
        System.out.println("round-trip=" + original.getAbsoluteFile().equals(decoded));
        try (InputStream contents = new FileInputStream(decoded)) {
            System.out.println("round-trip-open=" + contents.read() + "|" + contents.read());
        }
        for (String text : new String[]{"relative", "http:opaque", "file:relative", "http:/path",
                "file://localhost/path?q#r", "file:/path?q#r", "file:/path?", "file:///#",
                "FILE:/a%2Fb/%00/%ED%A0%80/", "file:////server/share//"}) {
            construct(text, new URI(text));
        }
        construct("null-uri", null);

        StringBuilder calls = new StringBuilder();
        describe("callback-unc", new CallbackFile("//server/share a", true, calls));
        describe("callback-relative", new CallbackFile("synthetic/path", false, calls));
        describe("callback-slashed", new CallbackFile("/last/", true, calls));
        System.out.println("calls=" + calls);
        File overridden = new File("ignored") {
            @Override
            public String getAbsolutePath() {
                return "/synthetic ü #";
            }
        };
        describe("absolute-path-callback", overridden);

        URISyntaxException failure = new URISyntaxException("illegal", "synthetic");
        try {
            new File("ignored") {
                @Override
                public File getAbsoluteFile() {
                    return raise(failure);
                }
            }.toURI();
            System.out.println("wrapped=missing");
        } catch (Error error) {
            System.out.println("wrapped=" + (error.getCause() == failure) + "|" + error.getMessage());
        }
    }
}
