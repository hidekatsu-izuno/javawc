public final class DefinedReferenceModule {
    private static Object retained;

    public static Object echo(Object value) {
        return value;
    }

    public static void remember(Object value) {
        retained = value;
    }

    public static Object recall() {
        return retained;
    }

    public static StringBuilder append(StringBuilder builder, String suffix) {
        return builder.append(suffix);
    }

    public static byte[] increment(byte[] values) {
        values[0]++;
        return values;
    }

    public static Object[] replace(Object[] values, Object value) {
        values[0] = value;
        return values;
    }

    public static int count(String value, int offset) {
        return value.length() + offset;
    }

    public static DefinedReferenceModule self(DefinedReferenceModule value) {
        return value;
    }

    public static void raise(RuntimeException failure) {
        throw failure;
    }
}
