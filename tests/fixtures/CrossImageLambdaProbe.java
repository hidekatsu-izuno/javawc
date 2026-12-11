package imagelambda;

import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.util.function.Function;
import java.util.function.IntUnaryOperator;

public final class CrossImageLambdaProbe {
    public interface Transform<T> {
        T apply(T value);
    }

    public interface AnyResult {
        Object get();
    }

    public interface TextResult {
        String get();
    }

    public static final class Body {
        private static int calls;

        public static IntUnaryOperator counter(int offset) {
            return value -> {
                calls++;
                if (value < 0) {
                    throw new IllegalArgumentException("lambda input:" + value);
                }
                return offset + value + calls;
            };
        }

        public static IntUnaryOperator second(int offset) {
            return value -> offset - value;
        }

        public static Transform<String> transform(String prefix) {
            return text -> prefix + text;
        }

        public static Function<String, String> function(String prefix) {
            return text -> prefix + text;
        }

        public static Object bothResults(String value) {
            return (AnyResult & TextResult) () -> value;
        }

        public static int invoke(IntUnaryOperator operator, int value) {
            return operator.applyAsInt(value);
        }

        public static int calls() {
            return calls;
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] classfile;
        try (InputStream input = CrossImageLambdaProbe.class.getResourceAsStream("/lambda-body.bin")) {
            classfile = input.readAllBytes();
        }
        Class<?> body = MethodHandles.lookup().defineHiddenClass(classfile, false).lookupClass();
        IntUnaryOperator counter = (IntUnaryOperator) body.getMethod("counter", int.class)
                .invoke(null, 10);
        IntUnaryOperator second = (IntUnaryOperator) body.getMethod("second", int.class)
                .invoke(null, 20);
        System.out.println("hidden lambda:" + counter.applyAsInt(4) + ":" + counter.applyAsInt(4)
                + ":" + second.applyAsInt(4) + ":" + (counter.getClass() != second.getClass()));
        try {
            counter.applyAsInt(-1);
        } catch (IllegalArgumentException expected) {
            System.out.println("exception:" + expected.getMessage());
        }
        @SuppressWarnings("unchecked")
        Transform<String> transform = (Transform<String>) body.getMethod("transform", String.class)
                .invoke(null, "hidden ");
        System.out.println("archive interface:" + transform.apply("text"));
        @SuppressWarnings("unchecked")
        Function<String, String> function = (Function<String, String>) body.getMethod("function", String.class)
                .invoke(null, "value ");
        System.out.println("generic builtin:" + function.apply("text"));
        Object results = body.getMethod("bothResults", String.class).invoke(null, "bridge");
        System.out.println("bridge:" + (((AnyResult) results).get() == ((TextResult) results).get()));
        IntUnaryOperator archive = value -> value + 100;
        System.out.println("archive lambda:" + body.getMethod("invoke", IntUnaryOperator.class, int.class)
                .invoke(null, archive, 3));
        System.out.println("calls:" + body.getMethod("calls").invoke(null));
    }
}
