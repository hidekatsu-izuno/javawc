import java.io.*;
import java.nio.file.*;
import java.util.*;

// Read the display locale hierarchy used by locale-display.zip. Only emit
// values that differ from the parent. Keep the root's literal fallbacks.
public class LocaleQualifiers {
    static final Locale main = new Locale("qzzz", "ZX");
    static final Locale list = new Locale("", "", "VVVVV_WWWWW");

    static Locale display(String id) {
        String[] f = id.split("\\|", -1);
        if (f[1].isEmpty()) return new Locale(f[0], f[2], f[3]);
        return new Locale.Builder().setLanguage(f[0]).setScript(f[1])
                .setRegion(f[2]).setVariant(f[3]).build();
    }

    static Map<String,String> names(Locale locale, List<String> keys, boolean extensions) {
        Map<String,String> names = new LinkedHashMap<>();
        String pattern = main.getDisplayName(locale);
        int index = pattern.indexOf("ZX");
        if (!pattern.startsWith("qzzz") || index < 4) throw new AssertionError(pattern);
        String prefix = pattern.substring(0, index);
        String suffix = pattern.substring(index + 2);
        names.put("Q\topen", prefix.substring(4));
        names.put("Q\tclose", suffix);
        names.put("Q\tjoin", list.getDisplayVariant(locale).replace("VVVVV", "").replace("WWWWW", ""));
        for (String key : keys) {
            String value;
            if (key.startsWith("S:")) {
                String script = key.substring(2);
                value = new Locale.Builder().setScript(script).build().getDisplayScript(locale);
                names.put("S\t" + script, value);
            } else if (key.startsWith("V:")) {
                String variant = key.substring(2);
                value = new Locale("", "", variant).getDisplayVariant(locale);
                names.put("Q\t" + key, value);
            } else if (extensions) {
                String name = Locale.forLanguageTag("qzzz-u-" + key).getDisplayName(locale);
                if (!name.startsWith(prefix) || !name.endsWith(suffix)) throw new AssertionError(name);
                value = name.substring(prefix.length(), name.length() - suffix.length());
                names.put("Q\t" + key, value);
            }
        }
        return names;
    }

    public static void main(String[] args) throws Exception {
        if (!System.getProperty("java.specification.version").equals(args[0])) throw new AssertionError();
        List<String> keys = Files.readAllLines(Paths.get(args[1]));
        List<String> headers = Files.readAllLines(Paths.get(args[2]));
        Set<String> parents = new HashSet<>();
        for (String row : headers) parents.add(row.split("\t", -1)[1]);
        Map<String,Map<String,String>> cache = new HashMap<>();
        PrintWriter out = new PrintWriter(new BufferedWriter(new OutputStreamWriter(System.out, "UTF-8")));
        for (String row : headers) {
            String[] ids = row.split("\t", -1);
            Map<String,String> current = names(display(ids[0]), keys, !args[0].equals("1.8"));
            if (parents.contains(ids[0])) cache.put(ids[0], current);
            Map<String,String> parent = ids[1].isEmpty() ? Collections.emptyMap() : cache.get(ids[1]);
            out.println("@\t" + row);
            current.forEach((key, value) -> {
                if (!value.equals(parent.get(key))) out.println(key + "\t" + value);
            });
        }
        out.flush();
    }
}
