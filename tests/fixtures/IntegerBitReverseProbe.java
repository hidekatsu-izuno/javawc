public final class IntegerBitReverseProbe {
    public static void main(String[] args) throws Exception {
        for (int i = 0; i < Integer.SIZE; i++) {
            int value = (1 << i) | 0x01802040;
            System.out.println(Integer.toHexString(Integer.reverse(value)) + ":"
                    + Integer.toHexString(Integer.reverseBytes(value)));
        }
        for (int i = 0; i < Long.SIZE; i++) {
            long value = (1L << i) | 0x80_017f_2345_6789L;
            System.out.println(Long.toHexString(Long.reverse(value)) + ":"
                    + Long.toHexString(Long.reverseBytes(value)));
        }
        System.out.println(Integer.class.getMethod("reverse", int.class).getReturnType().getName());
        System.out.println(Long.class.getMethod("reverseBytes", long.class).getReturnType().getName());
    }
}
