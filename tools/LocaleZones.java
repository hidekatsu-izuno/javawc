// Reference data generator for tools/locale-zones.py. Run with OpenJDK 11 or later.
import java.util.Map;
import java.util.TreeMap;

public class LocaleZones {
    @SuppressWarnings("unchecked")
    public static void main(String[] args) throws ReflectiveOperationException {
        if (Runtime.version().feature() != Integer.parseInt(args[0])) {
            throw new IllegalArgumentException("Expected Java " + args[0]);
        }
        Class<?> type = Class.forName("sun.util.cldr.CLDRBaseLocaleDataMetaInfo");
        Object metadata = type.getConstructor().newInstance();
        Map<String, String> zones = (Map<String, String>) type.getMethod("tzCanonicalIDs").invoke(metadata);
        new TreeMap<>(zones).forEach((key, id) -> {
            if (key.matches("[a-z0-9]{3,8}")) System.out.println(key + " " + id);
        });
    }
}
