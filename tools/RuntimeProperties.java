// Offline measurement only. Never inspect the host JDK at guest startup.
import java.io.*;
import java.nio.file.*;
import java.util.*;

public final class RuntimeProperties {
    public static void main(String[] args) throws Exception {
        String version = System.getProperty("java.specification.version");
        if (version.equals("1.8")) version = "8";
        if (!Paths.get(args[0]).getFileName().toString().equals(version))
            throw new IllegalArgumentException("Unexpected Java version " + version + " for " + args[0]);
        Path home = Paths.get(System.getProperty("java.home"), version.equals("8") ? "lib" : "conf");
        for (String file : new String[]{"logging.properties", "net.properties",
                "jaxp.properties", "security/java.security"}) {
            Path source = home.resolve(file);
            if (Files.notExists(source)) continue;
            Properties values = new Properties();
            try (InputStream in = Files.newInputStream(source)) {
                values.load(in);
            }
            if (values.containsKey("include"))
                throw new IOException("Cannot flatten security includes in " + source);
            Path out = Paths.get(args[0], source.getFileName().toString());
            if (args.length == 2) {
                Properties restored = new Properties();
                try (InputStream in = Files.newInputStream(out)) {
                    restored.load(in);
                }
                if (!values.equals(restored)) throw new IOException("Changed properties in " + source);
                continue;
            }
            // Properties.store escapes whitespace, separators and non-ASCII. Remove its
            // timestamp and sort the independent entries for reproducible comparison.
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            values.store(bytes, null);
            List<String> lines = new ArrayList<>();
            for (String line : bytes.toString("ISO-8859-1").split("\\r?\\n")) {
                if (!line.startsWith("#")) lines.add(line);
            }
            Collections.sort(lines);
            Files.write(out, lines, java.nio.charset.StandardCharsets.ISO_8859_1);
            Files.copy(source, out.resolveSibling(out.getFileName() + ".raw"));
        }
    }
}
