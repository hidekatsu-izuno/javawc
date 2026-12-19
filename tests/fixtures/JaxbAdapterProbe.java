import jakarta.xml.bind.DatatypeConverter;
import jakarta.xml.bind.annotation.adapters.*;
import java.util.Arrays;

public class JaxbAdapterProbe {
    static final class Custom extends CollapsedStringAdapter {
        public String unmarshal(String value) {
            return "custom:" + super.unmarshal(value);
        }
        static boolean whitespace(char ch) { return isWhiteSpace(ch); }
    }

    public static void main(String[] args) throws Exception {
        var collapsed = new CollapsedStringAdapter();
        var normalized = new NormalizedStringAdapter();
        System.out.println(Custom.whitespace(' ') + "/" + Custom.whitespace('\f'));
        for (String value : new String[]{null, "", "abc", "  a\t\n b  ", " \r \n", "a\u00a0b", "あ\r\n😀"}) {
            String left = collapsed.unmarshal(value);
            String right = normalized.unmarshal(value);
            System.out.println("[" + left + "]/[" + right + "]/" + (left == value) + "/" + (right == value));
            System.out.println(collapsed.marshal(value) == value && normalized.marshal(value) == value);
        }
        XmlAdapter<String,String> custom = new Custom();
        System.out.println(custom.unmarshal(" a  b "));
        XmlAdapter<String,byte[]> adapter = new HexBinaryAdapter();
        System.out.println(adapter.marshal(null) == null && adapter.unmarshal(null) == null);
        for (String value : new String[]{"", "00", "01aB8fff", "0123456789abcdef"}) {
            byte[] bytes = adapter.unmarshal(value);
            System.out.println(Arrays.toString(bytes) + "/" + adapter.marshal(bytes));
            String encoded = DatatypeConverter.printBase64Binary(bytes);
            System.out.println(encoded + "/" + DatatypeConverter.printHexBinary(DatatypeConverter.parseBase64Binary(encoded)));
        }
        for (String value : new String[]{"a", "XX", " 0", "１２"}) {
            try {
                DatatypeConverter.parseHexBinary(value);
            } catch (IllegalArgumentException expected) {
                System.out.println(expected.getMessage());
            }
        }
        for (String text : new String[]{"T W\tFu\n", "TQ==", "TWE=", "TW", "T!W!Fu", "YWJjZA=="}) {
            System.out.println(Arrays.toString(DatatypeConverter.parseBase64Binary(text)));
        }
    }
}
