package imagetypes;

import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.List;

public final class CrossImageTypeProbe {
    public interface Marker {}

    public static class Base implements Marker {}

    public static final class Payload extends Base {}

    private static final class Loader extends ClassLoader {
        Class<?> define(byte[] bytes) {
            return defineClass(null, bytes, 0, bytes.length);
        }
    }

    public static final class Body {
        public static Object slot;

        public static Class<?> typeOf(Object value) {
            return value.getClass();
        }

        public static boolean accepts(Object value) {
            return value instanceof Payload && value instanceof Base && value instanceof Marker;
        }

        public static Object cast(Object value) {
            return (Payload) value;
        }

        public static boolean rejects(Object value) {
            return !(value instanceof Payload) && !(value instanceof Base) && !(value instanceof Marker);
        }

        public static boolean hierarchy(Class<?> actual) {
            return Base.class.isAssignableFrom(actual) && Marker.class.isAssignableFrom(actual)
                    && !List.class.isAssignableFrom(actual);
        }

        public static boolean otherLoader(Object value) {
            return !(value instanceof Payload) && value instanceof Base && value instanceof Marker
                    && !Payload.class.isAssignableFrom(value.getClass());
        }

        public static boolean arrayType(Object value) {
            return value.getClass() == Payload[].class && value instanceof Base[] && value instanceof Marker[]
                    && !(value instanceof List[]);
        }

        public static boolean libraryType(Object value) {
            return value.getClass().getName().equals("java.util.ArrayList")
                    && value instanceof ArrayList && value instanceof List && List.class.cast(value) == value;
        }

        public static Object classData() throws IllegalAccessException {
            return MethodHandles.classData(MethodHandles.lookup(), "_", Payload.class);
        }

        public static Object list() {
            return new ArrayList<>();
        }

        public static Object fieldValue() {
            return Payload.class.cast(slot);
        }
    }

    private static byte[] bytes(String resource) throws Exception {
        try (InputStream stream = CrossImageTypeProbe.class.getResourceAsStream(resource)) {
            return stream.readAllBytes();
        }
    }

    public static void main(String[] args) throws Exception {
        var lookup = MethodHandles.lookup();
        Payload value = new Payload();
        Class<?> body = lookup.defineHiddenClassWithClassData(bytes("/image-types.bin"), value, false,
                MethodHandles.Lookup.ClassOption.NESTMATE).lookupClass();
        Method typeOf = body.getMethod("typeOf", Object.class);
        Method accepts = body.getMethod("accepts", Object.class);
        Method cast = body.getMethod("cast", Object.class);
        System.out.println("class mirror:" + (typeOf.invoke(null, value) == Payload.class));
        System.out.println("bytecode instanceof:" + accepts.invoke(null, value));
        try {
            System.out.println("bytecode checkcast:" + (cast.invoke(null, value) == value));
        } catch (java.lang.reflect.InvocationTargetException failure) {
            System.out.println("bytecode checkcast:" + failure.getCause().getClass().getSimpleName());
        }
        System.out.println("unrelated:" + body.getMethod("rejects", Object.class).invoke(null, new Object()));
        System.out.println("hierarchy:" + body.getMethod("hierarchy", Class.class).invoke(null, Payload.class));
        System.out.println("array:" + body.getMethod("arrayType", Object.class).invoke(null, (Object) new Payload[] {value}));
        System.out.println("library:" + body.getMethod("libraryType", Object.class).invoke(null, new ArrayList<>()));
        Object other = new Loader().define(bytes("/image-payload.bin")).getConstructor().newInstance();
        System.out.println("distinct defining loader:" + body.getMethod("otherLoader", Object.class).invoke(null, other));
        Object list = body.getMethod("list").invoke(null);
        System.out.println("library result:" + (list instanceof List)
                + ":" + (ArrayList.class.cast(list) == list)
                + ":" + list.getClass().getName());
        Payload input = new Payload();
        body.getField("slot").set(null, input);
        System.out.println("field transfer:" + (body.getField("slot").get(null) == input)
                + ":" + (body.getMethod("fieldValue").invoke(null) == input));
        try {
            System.out.println("class data:" + (body.getMethod("classData").invoke(null) == value));
        } catch (java.lang.reflect.InvocationTargetException failure) {
            System.out.println("class data:" + failure.getCause().getClass().getSimpleName());
        }
    }
}
