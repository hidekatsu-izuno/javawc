import java.util.HexFormat;

public class HexFormatProbe {
    public static void main(String[] args) {
        byte[] data = {0, 9, 10, 15, 16, 127, -128, -1};
        HexFormat basic = HexFormat.of();
        HexFormat styled = HexFormat.ofDelimiter("🔹").withPrefix("[").withSuffix("]").withUpperCase();
        for (HexFormat format : new HexFormat[]{basic, styled}) {
            System.out.println(format.toString());
            System.out.println(format.hashCode());
            HexFormat copy = HexFormat.ofDelimiter(new String(format.delimiter()))
                    .withPrefix(new String(format.prefix())).withSuffix(new String(format.suffix()));
            if (format.isUpperCase()) copy = copy.withUpperCase();
            System.out.println(format.equals(copy) + ":" + copy.equals(format) + ":"
                    + (copy.hashCode() == format.hashCode()));
            System.out.println(format.equals(null) + ":" + format.equals("") + ":"
                    + format.equals(format.withDelimiter("!")) + ":"
                    + format.equals(format.withPrefix("<")) + ":"
                    + format.equals(format.withSuffix(">")) + ":"
                    + format.equals(format.withUpperCase()) + ":" + format.equals(format.withLowerCase()));
            System.out.println(format.toHexDigits((byte) -2) + ":" + format.toHexDigits((char) 0xab)
                    + ":" + format.toHexDigits((short) -300) + ":" + format.toHexDigits(-7)
                    + ":" + format.toHexDigits(Long.MIN_VALUE));
            for (int width = 0; width <= 16; width++) {
                System.out.println(width + ":" + format.toHexDigits(0xfedcba9876543210L, width)
                        + ":" + format.toHexDigits(10L, width));
            }
            for (int width : new int[]{-1, 17, Integer.MIN_VALUE, Integer.MAX_VALUE}) {
                try {
                    format.toHexDigits(0, width);
                    throw new AssertionError();
                } catch (IllegalArgumentException expected) {
                    System.out.println(expected.getMessage());
                }
            }
        }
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
