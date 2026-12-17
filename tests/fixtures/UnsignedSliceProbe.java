public final class UnsignedSliceProbe implements CharSequence {
    private final String value;
    private final StringBuilder trace = new StringBuilder();

    UnsignedSliceProbe(String text) { value = "[" + text + "]"; }
    public int length() { trace.append('L'); return value.length(); }
    public char charAt(int index) { trace.append(index).append(','); return value.charAt(index); }
    public CharSequence subSequence(int begin, int end) {
        trace.append('S');
        return value.substring(begin, end);
    }
    public String toString() { trace.append('T'); return value; }

    static void check(String input, int radix, int begin, int end) {
        for (boolean wide : new boolean[]{false, true}) {
            UnsignedSliceProbe s = new UnsignedSliceProbe(input);
            try {
                long n = wide ? Long.parseUnsignedLong(s, begin, end, radix)
                              : Integer.parseUnsignedInt(s, begin, end, radix);
                System.out.print(n);
            } catch (RuntimeException e) {
                System.out.print(e.getClass().getName() + ":" + e.getMessage());
            }
            System.out.println(" " + s.trace);
        }
    }

    public static void main(String[] args) throws Exception {
        Class<?>[] signature = {CharSequence.class, int.class, int.class, int.class};
        System.out.println(Integer.class.getMethod("parseUnsignedInt", signature)
                .invoke(null, new StringBuilder("[4294967295]"), 1, 11, 10));
        System.out.println(Long.class.getMethod("parseUnsignedLong", signature)
                .invoke(null, "[ffffffffffffffff]", 1, 17, 16));
        System.out.println(Integer.parseInt("[-2147483648]", 1, 12, 10));
        System.out.println(Long.parseLong("[-9223372036854775808]", 1, 21, 10));
        for (String text : new String[]{"", "+", "-1", "+123", "０１２", "١٢٣",
                "2x3", "4294967295", "4294967296", "18446744073709551615",
                "18446744073709551616", "1844674407370955161x", "18446744!73709551615",
                "9999999999999999999999999", "ffffffff", "ffffffffffffffff",
                "+FFFFFFFFFFFFFFFF", "10000000000000000", "3w5e11264sgsf"}) {
            for (int radix : new int[]{10, 16, 36}) check(text, radix, 1, text.length() + 1);
        }
        for (int radix : new int[]{1, 37}) {
            check("", radix, 1, 1);
            check("-1", radix, 1, 3);
            check("1", radix, 1, 2);
        }
        check("1", 10, -1, 1);
        check("1", 10, 2, 1);
        check("1", 10, 1, 4);
    }
}
