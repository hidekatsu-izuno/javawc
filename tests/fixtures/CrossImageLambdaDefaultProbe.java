package lambdadefault;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.util.function.Function;

public final class CrossImageLambdaDefaultProbe {
    public interface Action {
        int apply(int value);

        default int repeat(int value) {
            return apply(value) + apply(value + 1);
        }

        default int echo(int value) {
            return apply(value);
        }
    }

    public interface Specific extends Action {
        @Override
        default int repeat(int value) {
            return 100 + Action.super.repeat(value);
        }
    }

    public interface Named {
        default String name() {
            return "marker:" + ((Action) this).echo(2);
        }
    }

    public static final class Body {
        private static int calls;

        public static Specific make(int offset) {
            return (Specific & Named) value -> {
                calls++;
                if (value < 0) {
                    throw new IllegalArgumentException("negative:" + value);
                }
                return offset + value;
            };
        }

        public static int repeat(Action action, int value) {
            return action.repeat(value);
        }

        public static Function<String, String> prefix(String prefix) {
            return value -> prefix + value;
        }

        public static int calls() {
            return calls;
        }
    }

    private static final class Loader extends ClassLoader {
        Class<?> define(byte[] bytes) {
            return defineClass(null, bytes, 0, bytes.length);
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] bytes;
        try (InputStream input = CrossImageLambdaDefaultProbe.class.getResourceAsStream("/lambda-default.bin")) {
            ByteArrayOutputStream sink = new ByteArrayOutputStream();
            byte[] buffer = new byte[4096];
            for (int count; (count = input.read(buffer)) != -1;) {
                sink.write(buffer, 0, count);
            }
            bytes = sink.toByteArray();
        }
        Class<?> body = new Loader().define(bytes);
        Action transferred = (Action) body.getMethod("make", int.class).invoke(null, 10);
        System.out.println("override:" + transferred.repeat(3));
        System.out.println("inherited:" + transferred.echo(7));
        System.out.println(((Named) transferred).name());
        try {
            transferred.repeat(-1);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        Action archive = (Specific) value -> value * 2;
        System.out.println("archive:" + body.getMethod("repeat", Action.class, int.class)
                .invoke(null, archive, 5));
        @SuppressWarnings("unchecked")
        Function<String, String> prefix = (Function<String, String>) body.getMethod("prefix", String.class)
                .invoke(null, "value:");
        System.out.println("standard:" + prefix.andThen(value -> "[" + value + "]").apply("text"));
        System.out.println("calls:" + body.getMethod("calls").invoke(null));
    }
}
