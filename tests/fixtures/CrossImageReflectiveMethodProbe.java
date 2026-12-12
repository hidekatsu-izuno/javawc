package reflectmethod;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.io.IOException;
import java.lang.annotation.ElementType;
import java.lang.annotation.Repeatable;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.reflect.Method;
import java.lang.reflect.Parameter;
import java.util.List;
import java.util.Map;

public final class CrossImageReflectiveMethodProbe {
    @Retention(RetentionPolicy.RUNTIME)
    @java.lang.annotation.Target({ElementType.METHOD, ElementType.PARAMETER})
    @Repeatable(Notes.class)
    public @interface Note {
        String value() default "default";
    }

    @Retention(RetentionPolicy.RUNTIME)
    @java.lang.annotation.Target({ElementType.METHOD, ElementType.PARAMETER})
    public @interface Notes {
        Note[] value();
    }

    @Retention(RetentionPolicy.RUNTIME)
    @java.lang.annotation.Target({ElementType.TYPE_USE, ElementType.TYPE_PARAMETER})
    @Repeatable(TypeMarks.class)
    public @interface TypeMark {
        String value();
    }

    @Retention(RetentionPolicy.RUNTIME)
    @java.lang.annotation.Target({ElementType.TYPE_USE, ElementType.TYPE_PARAMETER})
    public @interface TypeMarks {
        TypeMark[] value();
    }

    @Note("first")
    @Note("second")
    public static <@TypeMark("variable") T extends @TypeMark("bound") Number & Comparable<T>, E extends Exception>
            @TypeMark("return") List<@TypeMark("left") @TypeMark("right") ? extends T> generic(
                    @Note("parameter") @TypeMark("formal") Map<String, T[]> input)
                    throws @TypeMark("throws") E {
        return null;
    }

    @SafeVarargs
    public static <T extends Number> void pack(
            int size, @Note("one") @Note("two") final List<@TypeMark("item") T>... input) {}

    public static final class Packet {
        public <T> Packet(@Note("ctor-one") @Note("ctor-two") List<@TypeMark("ctor-item") T> data) {}

        public Packet(String data) {}
    }

    public static class Base {
        public String map(long number) {
            return "base:" + number;
        }

        public Object covariant() {
            return "base";
        }
    }

    public static final class Target extends Base {
        private static int calls;

        @Override
        public String map(long number) {
            return "target:" + number;
        }

        @Override
        public String covariant() {
            return "override";
        }

        public static long stat(long value) throws IOException {
            if (value < 0) {
                throw new IllegalArgumentException("negative");
            }
            return value + ++calls;
        }

        private static String secret() {
            return "secret:" + calls;
        }

        public static void append(String[] values) {
            values[0] = "updated";
        }
    }

    private static final class Loader extends ClassLoader {
        Class<?> define(byte[] bytes) {
            return defineClass(null, bytes, 0, bytes.length);
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] classfile;
        try (InputStream input = CrossImageReflectiveMethodProbe.class.getResourceAsStream("/reflect-method.bin")) {
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            byte[] buffer = new byte[4096];
            for (int count; (count = input.read(buffer)) != -1;) {
                bytes.write(buffer, 0, count);
            }
            classfile = bytes.toByteArray();
        }
        Class<?> body = new Loader().define(classfile);
        Method execute = body.getMethod("execute", Method.class, Object.class, Object[].class);
        Method stat = Target.class.getMethod("stat", long.class);
        Method map = Base.class.getDeclaredMethod("map", long.class);
        Method secret = Target.class.getDeclaredMethod("secret");
        Method append = Target.class.getDeclaredMethod("append", String[].class);
        Target target = new Target();
        System.gc();

        System.out.println("calls:" + stat.invoke(null, 10L) + ":"
                + execute.invoke(null, stat, new Object(), new Object[] {(short) 10}) + ":"
                + execute.invoke(null, map, target, new Object[] {7}));
        Method returned = (Method) body.getMethod("find").invoke(null);
        System.out.println("return:" + returned.invoke(null, 10L));
        System.out.println("metadata:" + body.getMethod("describe", Method.class).invoke(null, stat));
        Object erased = returned;
        System.out.println("identity:" + erased.equals(stat) + ":" + stat.equals(erased)
                + ":" + stat.equals(map) + ":" + stat.equals(null) + ":" + (erased.hashCode() == stat.hashCode())
                + ":" + (returned.getDeclaringClass() == Target.class) + ":" + returned.getName());
        Method covariant = Target.class.getDeclaredMethod("covariant");
        for (Method method : Target.class.getDeclaredMethods()) {
            if ("covariant".equals(method.getName()) && method.isBridge()) {
                System.out.println("bridge:" + execute.invoke(null, method, target, null)
                        + ":" + method.equals(covariant) + ":" + covariant.equals(method));
            }
        }
        String[] values = {"original"};
        Object result = execute.invoke(null, append, null, new Object[] {values});
        System.out.println("array:" + (result == null) + ":" + values[0]);
        System.out.println("errors:" + execute.invoke(null, stat, null, new Object[] {-1L}) + ":"
                + execute.invoke(null, stat, null, new Object[] {"wrong"}) + ":"
                + execute.invoke(null, map, "wrong", new Object[] {7L}) + ":"
                + execute.invoke(null, map, null, new Object[] {7L}));
        Object denied = execute.invoke(null, secret, null, null);
        secret.setAccessible(true);
        System.out.println("access:" + denied + ":" + execute.invoke(null, secret, null, null));

        Method generic = CrossImageReflectiveMethodProbe.class.getMethod("generic", Map.class);
        Method defaultValue = Note.class.getDeclaredMethod("value");
        System.out.println(body.getMethod("describeGeneric", Method.class, Method.class)
                .invoke(null, generic, defaultValue));

        Method pack = CrossImageReflectiveMethodProbe.class.getMethod("pack", int.class, List[].class);
        Parameter parameter = pack.getParameters()[1];
        Parameter constructor = Packet.class.getConstructor(List.class).getParameters()[0];
        System.out.println(body.getMethod("describeParameters", Parameter.class, Parameter.class)
                .invoke(null, parameter, constructor));
        Parameter returnedParameter = (Parameter) body.getMethod("lookupParameter").invoke(null);
        System.out.println("parameter-return:" + parameter.equals(returnedParameter)
                + ":" + returnedParameter.equals(parameter) + ":" + returnedParameter.getParameterizedType().getTypeName());
    }
}
