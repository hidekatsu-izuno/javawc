import java.security.KeyStore;
import java.security.PKCS12Attribute;
import java.util.Arrays;
import java.util.TimeZone;

public class Pkcs12AttributeProbe {
    private interface Checked {
        void run();
    }

    private static byte[] bytes(int... values) {
        byte[] encoded = new byte[values.length];
        for (int index = 0; index < values.length; index++) {
            encoded[index] = (byte) values[index];
        }
        return encoded;
    }

    private static byte[] field(int tag, byte[] value) {
        byte[] encoded = new byte[value.length + 2];
        encoded[0] = (byte) tag;
        encoded[1] = (byte) value.length;
        System.arraycopy(value, 0, encoded, 2, value.length);
        return encoded;
    }

    private static byte[] attribute(int tag, byte[] value) {
        byte[] member = field(0x31, field(tag, value));
        byte[] attribute = new byte[3 + member.length];
        attribute[0] = 6;
        attribute[1] = 1;
        attribute[2] = 42;
        System.arraycopy(member, 0, attribute, 3, member.length);
        return field(0x30, attribute);
    }

    private static void parse(String label, int tag, byte[] payload) {
        System.out.println(label + "=" + new PKCS12Attribute(attribute(tag, payload)));
    }

    private static void error(String label, Checked action) {
        try {
            action.run();
            System.out.println(label + "=none");
        } catch (RuntimeException expected) {
            Throwable cause = expected.getCause();
            System.out.println(label + "=" + expected.getClass().getSimpleName()
                    + ":" + expected.getMessage() + ":" + (cause == null ? "" : cause.getClass().getSimpleName()));
        }
    }

    public static void main(String[] args) throws Exception {
        PKCS12Attribute plain = new PKCS12Attribute("1.2.840.113549.1.9.20", "Aé🌱");
        byte[] input = plain.getEncoded();
        PKCS12Attribute fromBytes = new PKCS12Attribute(input);
        KeyStore.Entry.Attribute exposed = fromBytes;
        System.out.println("roundtrip=" + exposed.getName() + ":" + exposed.getValue()
                + ":" + plain.equals(fromBytes) + ":" + plain.hashCode() + ":" + fromBytes.hashCode());
        input[0] = 0;
        byte[] output = fromBytes.getEncoded();
        output[0] = 0;
        System.out.println("copies=" + (fromBytes.getEncoded()[0] == 48)
                + ":" + Arrays.equals(plain.getEncoded(), fromBytes.getEncoded()));

        PKCS12Attribute name = new PKCS12Attribute("2.0040.999999999999999999999999999", "[z, 00:00:AF, q, ]");
        System.out.println("input=" + name);
        System.out.println("canonical=" + new PKCS12Attribute(name.getEncoded()));
        for (String value : new String[]{"[]", "[, ]", "[foo, , bar]", "00:00", "AA", "ab:001"}) {
            PKCS12Attribute attribute = new PKCS12Attribute("1.2", value);
            System.out.println("list=" + value + ":" + new PKCS12Attribute(attribute.getEncoded()).getValue());
        }
        parse("boolean", 1, bytes(255));
        parse("integer", 2, bytes(255, 127));
        parse("object-id", 6, bytes(42, 3));
        parse("IA5", 22, bytes(65, 64, 66));
        parse("BMP", 30, bytes(0, 65, 0, 233));
        parse("binary", 3, bytes(0, 171, 2));

        TimeZone.setDefault(TimeZone.getTimeZone("UTC"));
        parse("utc", 23, "260301220900Z".getBytes("US-ASCII"));
        parse("generalized", 24, "20260302000900.001+0200".getBytes("US-ASCII"));
        error("null-name", () -> new PKCS12Attribute(null, "value"));
        error("null-value", () -> new PKCS12Attribute("1.2", null));
        error("null-encoding", () -> new PKCS12Attribute((byte[]) null));
        error("bad-name", () -> new PKCS12Attribute("1.40.2", "value"));
        error("bad-sequence", () -> new PKCS12Attribute(bytes(48, 2, 6, 1)));
    }
}
