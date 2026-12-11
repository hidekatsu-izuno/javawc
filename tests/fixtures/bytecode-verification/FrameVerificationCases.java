public final class FrameVerificationCases {
    public static int returnValue() {
        return 42;
    }

    public static int choose(boolean condition) {
        return condition ? 17 : 19;
    }

    public static int arrayLength(Object value) {
        return ((int[]) value).length;
    }

    public static String reference(Object value) {
        return (String) value;
    }

    public static String[] referenceArray(Object[] value) {
        String[] result = (String[]) value;
        return result;
    }

    public static Runnable interfaceReference(Object value) {
        Object input = value;
        Runnable result = (Runnable) input;
        return result;
    }

    public static long run() {
        Object values = new int[] {7, 8, 9};
        long total = 0;
        try {
            for (int index = 0; index < arrayLength(values); index++) {
                total += choose(index == 0);
            }
        } catch (IllegalArgumentException failure) {
            return -1;
        }
        return total + returnValue();
    }
}
