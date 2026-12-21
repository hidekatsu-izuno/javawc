import java.io.BufferedReader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Locale;
import java.util.ResourceBundle;

// Run on the reference JDK 8 only. Level.getLocalizedName() may transform
// the value returned by ResourceBundle.getString(), so compare raw strings.
public class BundleLoggingDataProbe {
    static final String[] KEYS = {"OFF", "SEVERE", "WARNING", "INFO", "CONFIG",
            "FINE", "FINER", "FINEST", "ALL"};

    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.ROOT);
        int total = 0, identical = 0, uppercaseOnly = 0;
        try (BufferedReader reader = Files.newBufferedReader(Paths.get(args[0]), StandardCharsets.UTF_8)) {
            for (String row; (row = reader.readLine()) != null;) {
                String[] fields = row.split("\t", -1);
                if (!fields[0].equals("8")) continue;
                if (fields.length != KEYS.length + 2) throw new AssertionError(row);
                Locale locale = Locale.forLanguageTag(fields[1]);
                ResourceBundle b = ResourceBundle.getBundle("sun.util.logging.resources.logging", locale);
                if (!b.keySet().equals(new HashSet<>(Arrays.asList(KEYS)))) throw new AssertionError(locale);
                int count = 0;
                for (int i = 0; i < KEYS.length; i++) {
                    String raw = b.getString(KEYS[i]), expected = fields[i + 2];
                    total++;
                    if (expected.equals(raw)) { identical++; count++; }
                    else if (expected.equals(raw.toUpperCase(b.getLocale()))) uppercaseOnly++;
                    else System.out.println("different " + locale + " " + KEYS[i]);
                }
                System.out.println(fields[1] + " " + b.getClass().getName() + " identical=" + count);
            }
        }
        if (total == 0) throw new AssertionError("no logging labels for Java 8");
        System.out.println("total=" + total + " identical=" + identical + " uppercaseOnly=" + uppercaseOnly);
    }
}
