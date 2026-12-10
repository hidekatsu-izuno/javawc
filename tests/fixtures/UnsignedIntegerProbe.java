public final class UnsignedIntegerProbe {
    public static void main(String[] args) throws Exception {
        for (String input : new String[] {
                null, "", "+", "-0", "+4294967295", "4294967296", "18446744073709551615",
                "+18446744073709551615", "18446744073709551616", "00018446744073709551615",
                "1844674407370955161x", "18446744!73709551615", "184467440737095516199X",
                "9999999999999999999999999999999", "１２３", "١٢٣", " 2", "2 ", "2\ud800"
        }) {
            parse(input, 10);
        }
        for (String input : new String[] {
                "ffffffff", "FFFFFFFFFFFFFFFF", "10000000000000000", "0xffff", "+Ｆｆ", "-",
                "9223372036854775807", "2gosa7pa2gv", "3w5e11264sgsf", "3w5e11264sgsg",
        }) {
            parse(input, 16);
            parse(input, 36);
        }
        for (int radix : new int[] {1, 37, Integer.MIN_VALUE}) {
            parse("", radix);
            parse("-1", radix);
            parse("1", radix);
        }
        System.out.println(Integer.toUnsignedString(Integer.parseUnsignedInt("4294967295")));
        System.out.println(Long.toUnsignedString(Long.parseUnsignedLong("18446744073709551615")));
        System.out.println(Integer.class.getMethod("parseUnsignedInt", String.class, int.class)
                .invoke(null, "ff", 16));
        System.out.println(Long.class.getMethod("parseUnsignedLong", String.class, int.class)
                .invoke(null, "ffffffffffffffff", 16));
    }

    private static void parse(String text, int radix) {
        try {
            System.out.print(Integer.toUnsignedString(Integer.parseUnsignedInt(text, radix)));
        } catch (NumberFormatException error) {
            System.out.print(error.getMessage());
        }
        System.out.print(" | ");
        try {
            System.out.println(Long.toUnsignedString(Long.parseUnsignedLong(text, radix)));
        } catch (NumberFormatException error) {
            System.out.println(error.getMessage());
        }
    }
}
