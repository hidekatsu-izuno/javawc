// Compile with javac --release 8. Run once per OpenJDK with no custom FileNameMap.
import java.io.*;
import java.net.URLConnection;
import java.util.*;

public class MimeTypes {
    public static void main(String[] args) throws Exception {
        Properties table = new Properties();
        String version = System.getProperty("java.specification.version");
        try (InputStream in = version.equals("1.8")
                ? new FileInputStream(new File(System.getProperty("java.home"), "lib/content-types.properties"))
                : Object.class.getResourceAsStream("/sun/net/www/content-types.properties")) {
            table.load(in);
        }
        Set<String> extensions = new TreeSet<>();
        for (String value : table.stringPropertyNames()) {
            for (String attr : table.getProperty(value).split(";")) {
                String[] parts = attr.split("=", 2);
                if (parts[0].trim().equals("file_extensions")) {
                    for (String ext : parts[1].split(",")) {
                        extensions.add(ext.trim().toLowerCase(Locale.ROOT));
                    }
                }
            }
        }
        System.out.println(version);
        for (String ext : extensions) {
            String mime = URLConnection.guessContentTypeFromName("file" + ext);
            if (mime != null) System.out.println(ext.substring(1) + " " + mime);
        }
    }
}
