import java.util.function.Function;

public final class OptionalLambdaLinkageProbe {
    public static final class OptionalType {}

    private static Object choose(boolean present) {
        if (!present) {
            return "untouched";
        }
        return (Function<OptionalType, String>) value -> "ran";
    }

    public static void main(String[] args) {
        System.out.println(choose(false));
        for (int i = 0; i < 2; i++) {
            try {
                choose(true);
                throw new AssertionError("Created a lambda without its required type");
            } catch (LinkageError expected) {
                for (Throwable cause = expected; cause != null; cause = cause.getCause()) {
                    System.out.println(cause.getClass().getName() + ":" + cause.getMessage());
                }
            }
        }
        System.out.println(choose(false));
    }
}
