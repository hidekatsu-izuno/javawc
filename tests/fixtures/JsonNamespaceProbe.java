import jakarta.json.Json;
import jakarta.json.JsonConfig.KeyStrategy;
import jakarta.json.JsonException;
import jakarta.json.JsonReaderFactory;
import jakarta.json.spi.JsonProvider;
import java.io.StringReader;
import java.util.HashMap;
import java.util.Map;

public class JsonNamespaceProbe {
    private static void check(Map<String, Object> settings, String key) {
        JsonReaderFactory factory = Json.createReaderFactory(settings);
        System.out.println(factory.getConfigInUse().containsKey(key));
        System.out.println(factory.createReader(new StringReader("{\"x\":1,\"x\":2}")).readObject().getInt("x"));
    }

    public static void main(String[] args) {
        String key = args[0] + ".json.JsonConfig.keyStrategy";
        Map<String, Object> settings = new HashMap<>();
        settings.put(key, KeyStrategy.FIRST);
        check(settings, key);
        settings.put("jakarta.json.JsonConfig.keyStrategy", KeyStrategy.LAST);
        check(settings, "jakarta.json.JsonConfig.keyStrategy");

        System.setProperty(args[0] + ".json.provider", "missing.Legacy");
        for (int i = 0; i < 2; i++) {
            try {
                JsonProvider.provider();
                System.out.println("default");
            } catch (JsonException e) {
                System.out.println(e.getMessage());
            }
            System.setProperty("jakarta.json.provider", "missing.Modern");
        }
    }
}
