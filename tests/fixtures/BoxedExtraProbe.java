public class BoxedExtraProbe {
    @SuppressWarnings("removal")
    public static void main(String[] args) throws Exception {
        for (int i = 0; i < 4; i++) {
            boolean a = (i & 1) != 0, b = i >= 2;
            System.out.println(Boolean.logicalAnd(a, b));
            System.out.println(Boolean.logicalOr(a, b));
            System.out.println(Boolean.logicalXor(a, b));
            System.out.println(Boolean.compare(a, b));
        }
        System.out.println(Short.reverseBytes((short)0x8091));
        System.out.println(new Float(1.25d).toString());
        System.out.println(Byte.compare((byte)-120, (byte)90));
        System.out.println(Integer.valueOf(-100).compareTo(200));
        System.out.println(Double.compare(-0d, 0d));
        for (double value : new double[]{0, -0d, 1.125, -3.7, Double.MIN_VALUE,
                Double.MIN_NORMAL, Double.MAX_VALUE, Double.POSITIVE_INFINITY,
                Double.NEGATIVE_INFINITY, Double.NaN}) {
            System.out.println(Double.toHexString(value));
        }
        for (float value : new float[]{0, -0f, 1.125f, -3.7f, Float.MIN_VALUE,
                Float.MIN_NORMAL, Float.MAX_VALUE, Float.POSITIVE_INFINITY,
                Float.NEGATIVE_INFINITY, Float.NaN}) {
            System.out.println(Float.toHexString(value));
        }
        ModernBoxed.run();
    }
}
