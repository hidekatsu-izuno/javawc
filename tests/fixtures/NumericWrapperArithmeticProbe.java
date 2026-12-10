import java.lang.reflect.Method;
import java.lang.reflect.Modifier;

public final class NumericWrapperArithmeticProbe {
    private static String floatBits(float value) {
        return Integer.toHexString(Float.floatToRawIntBits(value));
    }

    private static String doubleBits(double value) {
        return Long.toHexString(Double.doubleToRawLongBits(value));
    }

    public static void main(String[] args) throws Exception {
        int i = Integer.MIN_VALUE;
        long l = Long.MIN_VALUE;
        System.out.println("int=" + Integer.min(i, 7) + ":" + Integer.max(i, 7)
                + ":" + Integer.sum(Integer.MAX_VALUE, 1) + ":" + Integer.sum(i, -1));
        System.out.println("long=" + Long.min(l, 7L) + ":" + Long.max(l, 7L)
                + ":" + Long.sum(Long.MAX_VALUE, 1L) + ":" + Long.sum(l, -1L));

        System.out.println("float=" + Float.min(1.25f, -3.5f) + ":" + Float.max(1.25f, -3.5f)
                + ":" + Float.sum(1.25f, -3.5f));
        System.out.println("double=" + Double.min(1.25, -3.5) + ":" + Double.max(1.25, -3.5)
                + ":" + Double.sum(1.25, -3.5));
        System.out.println("float-zero=" + floatBits(Float.min(0.0f, -0.0f)) + ":"
                + floatBits(Float.min(-0.0f, 0.0f)) + ":" + floatBits(Float.max(0.0f, -0.0f))
                + ":" + floatBits(Float.max(-0.0f, 0.0f)) + ":" + floatBits(Float.sum(-0.0f, -0.0f)));
        System.out.println("double-zero=" + doubleBits(Double.min(0.0, -0.0)) + ":"
                + doubleBits(Double.min(-0.0, 0.0)) + ":" + doubleBits(Double.max(0.0, -0.0))
                + ":" + doubleBits(Double.max(-0.0, 0.0)) + ":" + doubleBits(Double.sum(-0.0, -0.0)));

        float nanF = Float.intBitsToFloat(0x7fc00042);
        float otherF = Float.intBitsToFloat(0xffc00037);
        double nanD = Double.longBitsToDouble(0x7ff8000000000042L);
        double otherD = Double.longBitsToDouble(0xfff8000000000037L);
        System.out.println("float-nan=" + floatBits(Float.min(nanF, 3.0f)) + ":"
                + floatBits(Float.min(3.0f, nanF)) + ":" + floatBits(Float.max(nanF, otherF))
                + ":" + floatBits(Float.max(otherF, nanF)) + ":" + Float.isNaN(Float.sum(nanF, 3.0f)));
        System.out.println("double-nan=" + doubleBits(Double.min(nanD, 3.0)) + ":"
                + doubleBits(Double.min(3.0, nanD)) + ":" + doubleBits(Double.max(nanD, otherD))
                + ":" + doubleBits(Double.max(otherD, nanD)) + ":" + Double.isNaN(Double.sum(nanD, 3.0)));
        System.out.println("nonfinite=" + floatBits(Float.max(0.0f, Float.POSITIVE_INFINITY)) + ":"
                + doubleBits(Double.min(0.0, Double.NEGATIVE_INFINITY)) + ":"
                + Float.isNaN(Float.sum(Float.POSITIVE_INFINITY, Float.NEGATIVE_INFINITY)) + ":"
                + Double.isNaN(Double.sum(Double.POSITIVE_INFINITY, Double.NEGATIVE_INFINITY)));
        System.out.println("math=" + floatBits(Math.min(nanF, 3.0f))
                + ":" + doubleBits(Math.max(3.0, nanD)) + ":" + doubleBits(Math.min(0.0, -0.0)));

        Class<?>[] boxes = { Integer.class, Long.class, Float.class, Double.class };
        Class<?>[] primitives = { int.class, long.class, float.class, double.class };
        for (int j = 0; j < boxes.length; j++) {
            for (String name : new String[] { "min", "max", "sum" }) {
                Method method = boxes[j].getMethod(name, primitives[j], primitives[j]);
                System.out.println(boxes[j].getSimpleName() + "." + name + ":"
                        + Modifier.isStatic(method.getModifiers()) + ":"
                        + (method.getReturnType() == primitives[j]));
            }
        }
    }
}
