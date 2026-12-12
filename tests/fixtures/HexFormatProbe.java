import java.util.HexFormat;

public class HexFormatProbe {
    public static void main(String[] args) {
        byte[] data = {0, 9, 10, 15, 16, 127, -128, -1};
        HexFormat basic = HexFormat.of();
        HexFormat styled = HexFormat.ofDelimiter("🔹").withPrefix("[").withSuffix("]").withUpperCase();
        System.out.println(basic.formatHex(data));
        System.out.println(styled.formatHex(data, 2, 8));
        System.out.println(styled.withLowerCase().withDelimiter("::").formatHex(data));
        System.out.println(styled.prefix() + styled.delimiter() + styled.suffix() + styled.isUpperCase());
        System.out.println("empty=" + styled.formatHex(data, 4, 4));
        System.out.println("digits=" + styled.toHighHexDigit(-3) + basic.toLowHexDigit(-3));
        try {
            styled.formatHex(data, 2, 9);
            throw new AssertionError();
        } catch (IndexOutOfBoundsException expected) {
            System.out.println(expected.getMessage());
        }
        try {
            basic.withSuffix(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null suffix");
        }
    }
}
