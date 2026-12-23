import java.util.Properties;

public class PlatformPropertiesProbe {
    public static void main(String[] args) {
        String[] keys = { "os.arch", "os.name", "os.version", "java.io.tmpdir",
                "java.specification.name", "java.specification.vendor", "sun.arch.data.model" };
        Properties original = System.getProperties();
        for (String key : keys) {
            String value = System.getProperty(key);
            System.out.println(key + "=" + value);
            if (!value.equals(original.getProperty(key))) throw new AssertionError(key);
            System.clearProperty(key);
            if (System.getProperty(key) != null) throw new AssertionError(key);
        }
        System.setProperties(null);
        for (String key : keys) System.out.println("reset " + key + "=" + System.getProperty(key));
    }
}
