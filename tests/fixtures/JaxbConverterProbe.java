import jakarta.xml.bind.DatatypeConverterInterface;
import static jakarta.xml.bind.DatatypeConverter.*;
import java.util.Iterator;
import java.util.List;
import javax.xml.namespace.NamespaceContext;
import javax.xml.namespace.QName;

public class JaxbConverterProbe {
    static class Names implements NamespaceContext {
        public String getNamespaceURI(String prefix) {
            return "p".equals(prefix) ? "urn:test" : prefix.isEmpty() ? "urn:default" : "";
        }
        public String getPrefix(String uri) { return "urn:test".equals(uri) ? "p" : null; }
        public Iterator<String> getPrefixes(String uri) { return List.of("p").iterator(); }
    }

    public static void main(String[] args) {
        try {
            setDatatypeConverter(null);
        } catch (IllegalArgumentException ex) {
            System.out.println("null provider");
        }
        if (args.length > 0) {
            setDatatypeConverter(new Custom(17));
            setDatatypeConverter(new Custom(29));
            System.out.println(parseInt("1") + "/" + printInt(12) + "/" + printHexBinary(new byte[]{1}));
            return;
        }
        String text = " text ";
        System.out.println(printString(parseString(text)) == text && printAnySimpleType(parseAnySimpleType(text)) == text);
        System.out.println(printByte(parseByte("255")) + "/" + printShort(parseShort("-65537")));
        System.out.println(printInt(parseInt(" + 1\t2 3 ")) + "/" + printLong(parseLong(" +12345678900 ")));
        System.out.println(printUnsignedInt(parseUnsignedInt("4294967295")) + "/" + printUnsignedShort(parseUnsignedShort("65535")));
        System.out.println(printInteger(parseInteger(" 123456789012345678901234567890 ")));
        System.out.println(printDecimal(parseDecimal(" 1.2300 ")));
        System.out.println(printDecimal(parseDecimal("1E+3")));
        System.out.println(parseDecimal("   ") == null);
        for (String v : new String[]{"true","false"," 1\n","0"}) {
            System.out.println(printBoolean(parseBoolean(v)));
        }
        for (String v : new String[]{"12.5","INF"," -INF ","NaN","-0.0"}) {
            System.out.println(printDouble(parseDouble(v)) + "/" + printFloat(parseFloat(v)));
        }
        try {
            parseDouble("Infinity");
        } catch (NumberFormatException ex) {
            System.out.println("bad float");
        }
        try {
            parseInt("a");
        } catch (NumberFormatException ex) {
            System.out.println(ex.getMessage());
        }
        Names ns = new Names();
        for (String name : new String[]{" p:key ", "other"}) {
            QName q = parseQName(name,ns);
            System.out.println(q.getNamespaceURI() + "/" + q.getLocalPart() + "/" + q.getPrefix() + "/" + printQName(q,ns));
        }
        try {
            parseQName("unknown:tag",ns);
        } catch (IllegalArgumentException ex) {
            System.out.println(ex.getMessage());
        }
        System.out.println(printDate(parseDate("2024-02-29Z")));
        System.out.println(printTime(parseTime("09:08:07.125+05:30")));
        System.out.println(printDateTime(parseDateTime(" 2025-01-02T12:34:56-04:00 ")));
        setDatatypeConverter(new Custom(17));
        System.out.println(parseInt("1"));
    }

    static final class Custom implements DatatypeConverterInterface {
        final int code;
        Custom(int code) { this.code = code; }
        public int parseInt(String s) { return code; }
        public String printInt(int i) { return "custom:" + i; }
        public String printHexBinary(byte[] bytes) { return "hex:" + bytes.length; }
        public String parseString(String v0) { throw new UnsupportedOperationException(); }
        public java.math.BigInteger parseInteger(String v0) { throw new UnsupportedOperationException(); }
        public long parseLong(String v0) { throw new UnsupportedOperationException(); }
        public short parseShort(String v0) { throw new UnsupportedOperationException(); }
        public java.math.BigDecimal parseDecimal(String v0) { throw new UnsupportedOperationException(); }
        public float parseFloat(String v0) { throw new UnsupportedOperationException(); }
        public double parseDouble(String v0) { throw new UnsupportedOperationException(); }
        public boolean parseBoolean(String v0) { throw new UnsupportedOperationException(); }
        public byte parseByte(String v0) { throw new UnsupportedOperationException(); }
        public javax.xml.namespace.QName parseQName(String v0, javax.xml.namespace.NamespaceContext v1) { throw new UnsupportedOperationException(); }
        public java.util.Calendar parseDateTime(String v0) { throw new UnsupportedOperationException(); }
        public byte[] parseBase64Binary(String v0) { throw new UnsupportedOperationException(); }
        public byte[] parseHexBinary(String v0) { throw new UnsupportedOperationException(); }
        public long parseUnsignedInt(String v0) { throw new UnsupportedOperationException(); }
        public int parseUnsignedShort(String v0) { throw new UnsupportedOperationException(); }
        public java.util.Calendar parseTime(String v0) { throw new UnsupportedOperationException(); }
        public java.util.Calendar parseDate(String v0) { throw new UnsupportedOperationException(); }
        public String parseAnySimpleType(String v0) { throw new UnsupportedOperationException(); }
        public String printString(String v0) { throw new UnsupportedOperationException(); }
        public String printInteger(java.math.BigInteger v0) { throw new UnsupportedOperationException(); }
        public String printLong(long v0) { throw new UnsupportedOperationException(); }
        public String printShort(short v0) { throw new UnsupportedOperationException(); }
        public String printDecimal(java.math.BigDecimal v0) { throw new UnsupportedOperationException(); }
        public String printFloat(float v0) { throw new UnsupportedOperationException(); }
        public String printDouble(double v0) { throw new UnsupportedOperationException(); }
        public String printBoolean(boolean v0) { throw new UnsupportedOperationException(); }
        public String printByte(byte v0) { throw new UnsupportedOperationException(); }
        public String printQName(javax.xml.namespace.QName v0, javax.xml.namespace.NamespaceContext v1) { throw new UnsupportedOperationException(); }
        public String printDateTime(java.util.Calendar v0) { throw new UnsupportedOperationException(); }
        public String printBase64Binary(byte[] v0) { throw new UnsupportedOperationException(); }
        public String printUnsignedInt(long v0) { throw new UnsupportedOperationException(); }
        public String printUnsignedShort(int v0) { throw new UnsupportedOperationException(); }
        public String printTime(java.util.Calendar v0) { throw new UnsupportedOperationException(); }
        public String printDate(java.util.Calendar v0) { throw new UnsupportedOperationException(); }
        public String printAnySimpleType(String v0) { throw new UnsupportedOperationException(); }
    }
}
