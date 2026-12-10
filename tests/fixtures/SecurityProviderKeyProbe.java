import java.security.InvalidParameterException;
import java.security.Key;
import java.security.Provider;
import java.util.HashMap;
import java.util.Map;

public final class SecurityProviderKeyProbe {
    private static final Provider PROVIDER = new Provider("Test", 1, "test") {};

    private static final class ProbeKey implements Key {
        private final String format;
        private int formatReads;

        ProbeKey(String format) { this.format = format; }
        public String getAlgorithm() { return "Probe"; }
        public String getFormat() { formatReads++; return format; }
        public byte[] getEncoded() { return new byte[]{1}; }
    }

    private static final class OtherKey implements Key {
        public String getAlgorithm() { return "Probe"; }
        public String getFormat() { return "other"; }
        public byte[] getEncoded() { return new byte[0]; }
    }

    public static void main(String[] args) {
        ProbeKey raw = new ProbeKey("RAW");
        ProbeKey lowercase = new ProbeKey("raw");
        ProbeKey noFormat = new ProbeKey(null);
        check(service("MessageDigest", null, null), null);
        check(service("unknown", "RAW", null), new Object());
        check(service("Cipher", null, null), new Object());
        check(service("CiPhEr", null, null), new Object());
        check(service("Cipher", null, null), null);
        check(service("Cipher", null, null), raw);
        System.out.println(raw.formatReads);
        Provider.Service byFormat = service("Cipher", "RAW|DER|", null);
        check(byFormat, raw);
        check(byFormat, lowercase);
        check(byFormat, noFormat);
        check(byFormat, null);
        Provider.Service byClass = service("Signature", null, "unknown.Key|" + ProbeKey.class.getName());
        check(byClass, lowercase);
        check(byClass, new OtherKey());
        check(byClass, null);
        check(byClass, lowercase);
        System.out.println(lowercase.formatReads);
        Provider.Service combined = service("Mac", "unused", "java.security.Key");
        check(combined, raw);
        check(combined, noFormat);
        System.out.println(raw.formatReads + ":" + noFormat.formatReads);
    }

    private static void check(Provider.Service service, Object parameter) {
        try {
            System.out.println(service.supportsParameter(parameter));
        } catch (InvalidParameterException expected) {
            System.out.println(expected.getMessage());
        }
    }

    private static Provider.Service service(String type, String formats, String classes) {
        Map<String, String> attributes = new HashMap<>();
        if (formats != null) attributes.put("SupportedKeyFormats", formats);
        if (classes != null) attributes.put("SupportedKeyClasses", classes);
        return new Provider.Service(PROVIDER, type, "Algorithm", "Impl", null, attributes);
    }
}
