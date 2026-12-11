package imagetypes;

import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.lang.reflect.Array;
import java.util.ArrayList;
import java.util.LinkedList;
import java.util.List;

public final class CrossImageClassIdentityProbe {
    public static final class Body {
        public static Class<?>[] classes() {
            return new Class<?>[] {
                LinkedList.class, ArrayList.class, List.class, ArrayList[].class,
                ArrayList[][].class, int[].class, int[][].class
            };
        }

        public static boolean receives(Class<?> type, Object values) {
            return type == ArrayList.class && values.getClass() == ArrayList.class
                    && type.getSuperclass() == ArrayList.class.getSuperclass()
                    && declaresList(type) && type.cast(values) == values;
        }

        public static Class<?> dynamicArray(Class<?> component) {
            return Array.newInstance(component, 0).getClass();
        }
    }

    private static boolean declaresList(Class<?> type) {
        for (Class<?> parent : type.getInterfaces()) {
            if (parent == List.class) {
                return true;
            }
        }
        return false;
    }

    public static void main(String[] args) throws Exception {
        final byte[] bytes;
        try (InputStream input = CrossImageClassIdentityProbe.class.getResourceAsStream("/image-class.bin")) {
            bytes = input.readAllBytes();
        }
        Class<?> body = MethodHandles.lookup().defineHiddenClass(
                bytes, false, MethodHandles.Lookup.ClassOption.NESTMATE).lookupClass();
        Object values = new ArrayList<>();
        System.out.println("from archive:" + body.getMethod("receives", Class.class, Object.class)
                .invoke(null, ArrayList.class, values));
        Class<?> early = (Class<?>) body.getMethod("dynamicArray", Class.class).invoke(null, LinkedList.class);
        Class<?>[] mirrors = (Class<?>[]) body.getMethod("classes").invoke(null);
        System.out.println("from hidden:" + (mirrors[0] == LinkedList.class)
                + ":" + (mirrors[1] == ArrayList.class) + ":" + (mirrors[2] == List.class));
        System.out.println("arrays:" + (mirrors[3] == ArrayList[].class)
                + ":" + (mirrors[4] == ArrayList[][].class) + ":" + (mirrors[5] == int[].class)
                + ":" + (mirrors[6] == int[][].class) + ":" + (early == LinkedList[].class));
        System.out.println("metadata:" + declaresList(mirrors[1])
                + ":" + (mirrors[3].getComponentType() == ArrayList.class)
                + ":" + (mirrors[1].getMethod("size").getDeclaringClass() == ArrayList.class)
                + ":" + (mirrors[2].getMethod("size").getDeclaringClass() == List.class));
    }
}
