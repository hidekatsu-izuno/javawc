public final class IntegerRadixProbe {
    public static void main(String[] args) throws Exception {
        for (int radix : new int[] {Integer.MIN_VALUE, 1, 2, 3, 8, 10, 16, 36, 37}) {
            System.out.println(Integer.toString(Integer.MIN_VALUE, radix) + " "
                    + Integer.toUnsignedString(-1, radix) + " " + Long.toString(Long.MIN_VALUE, radix)
                    + " " + Long.toUnsignedString(-1L, radix) + " " + Long.toString(0L, radix));
        }
        System.out.println(Integer.toUnsignedString(-1) + " " + Long.toUnsignedString(-1L));
        System.out.println(Integer.toBinaryString(-1) + " " + Long.toOctalString(-1L));
        System.out.println(Long.class.getMethod("toString", long.class, int.class).invoke(null, -71L, 36));
    }
}
