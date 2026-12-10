// Build once, then run with OptionalType omitted or with only Parent omitted.
public final class OptionalArrayResolutionProbe {
    static class Parent {}
    static class OptionalType extends Parent {}

    interface Action {
        Object run();
    }

    private static void report(String action, Action operation) {
        try {
            Object value = operation.run();
            System.out.println(action + " " + value.getClass().getName());
        } catch (NoClassDefFoundError error) {
            Throwable cause = error.getCause();
            System.out.println(action + " " + error.getMessage() + " | "
                + (cause == null ? null : cause.getClass().getName() + ": " + cause.getMessage()));
        }
    }

    private static Object object(boolean create) {
        return create ? new OptionalType() : "not requested";
    }

    private static Object array() {
        return new OptionalType[1];
    }

    private static Object outerArray() {
        return new OptionalType[1][];
    }

    private static Object matrix() {
        return new OptionalType[1][0];
    }

    private static Object mirror() {
        return OptionalType[][].class;
    }

    public static void main(String[] args) {
        Object absent = null;
        System.out.println(object(false));
        System.out.println("null cast " + ((OptionalType[][]) absent == null));
        System.out.println("null test " + (absent instanceof OptionalType[][]));
        for (int attempt = 0; attempt < 2; attempt++) {
            report("class", () -> object(true));
            report("array", OptionalArrayResolutionProbe::array);
            report("outer", OptionalArrayResolutionProbe::outerArray);
            report("matrix", OptionalArrayResolutionProbe::matrix);
            report("mirror", OptionalArrayResolutionProbe::mirror);
        }
    }
}
