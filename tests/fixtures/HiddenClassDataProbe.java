package hiddencheck;

import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodHandles.Lookup;
import java.lang.invoke.MethodHandles.Lookup.ClassOption;
import java.util.ArrayList;
import java.util.List;

public final class HiddenClassDataProbe {
    public static int initializations;
    private static int secret = 17;

    public static final class Body {
        private static final Object DATA;

        static {
            try {
                DATA = MethodHandles.classData(MethodHandles.lookup(), "_", Object.class);
                initializations++;
            } catch (IllegalAccessException failure) {
                throw new AssertionError(failure);
            }
        }

        public static Object initializedData() {
            return DATA;
        }

        public static int readSecret() {
            return secret + initializations;
        }
    }

    private static byte[] read(String name) throws Exception {
        try (InputStream input = HiddenClassDataProbe.class.getResourceAsStream(name)) {
            return input.readAllBytes();
        }
    }

    public static void main(String[] args) throws Exception {
        Lookup lookup = MethodHandles.lookup();
        byte[] body = read("/hidden-data-body.bin");
        String text = new String("shared");
        var values = new ArrayList<Object>();
        values.add(Byte.valueOf((byte) 42));
        values.add(text);
        values.add(null);
        Lookup defined = lookup.defineHiddenClassWithClassData(body, values, false, ClassOption.NESTMATE);
        System.out.println("lazy:" + initializations);
        try {
            MethodHandles.classData(defined, null, Object.class);
            throw new AssertionError("Null class-data name accepted");
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid name:" + expected.getMessage());
        }
        try {
            Lookup transferred = MethodHandles.privateLookupIn(defined.lookupClass(), lookup);
            MethodHandles.classData(transferred, "_", Object.class);
            throw new AssertionError("Transferred lookup could read class data");
        } catch (IllegalAccessException expected) {
            System.out.println("original required:" + initializations);
        }
        System.out.println("data:" + (MethodHandles.classData(defined, "_", List.class) == values)
                + ":" + initializations
                + ":" + (defined.lookupClass().getMethod("initializedData").invoke(null) == values)
                + ":" + (defined.lookupClass().getNestHost() == HiddenClassDataProbe.class)
                + ":" + defined.lookupClass().getMethod("readSecret").invoke(null));
        System.out.println("elements:" + MethodHandles.classDataAt(defined, "_", long.class, 0)
                + ":" + (MethodHandles.classDataAt(defined, "_", String.class, 1) == text)
                + ":" + (MethodHandles.classDataAt(defined, "_", Object.class, 2) == null));
        System.out.println("same wrapper:" + (MethodHandles.classDataAt(defined, "_", byte.class, 0) == values.get(0)));
        try {
            MethodHandles.classDataAt(defined, "_", char.class, 0);
            throw new AssertionError("Byte narrowed to char");
        } catch (ClassCastException expected) {
            System.out.println("bad primitive:" + expected.getMessage());
        }
        try {
            MethodHandles.classDataAt(defined, "_", int.class, 2);
            throw new AssertionError("Null converted to int");
        } catch (NullPointerException expected) {
            System.out.println("null primitive rejected");
        }
        try {
            MethodHandles.classDataAt(defined, "_", Object.class, 3);
            throw new AssertionError("Index out of bounds accepted");
        } catch (IndexOutOfBoundsException expected) {
            System.out.println("list bounds checked");
        }
        try {
            lookup.defineHiddenClassWithClassData(body, null, false);
            throw new AssertionError("Null class data accepted");
        } catch (NullPointerException expected) {
            System.out.println("null class data rejected");
        }
        try {
            lookup.defineHiddenClassWithClassData(body, values, false, ClassOption.STRONG, ClassOption.STRONG);
            throw new AssertionError("Duplicate hidden class option accepted");
        } catch (IllegalArgumentException expected) {
            System.out.println("duplicate option:" + expected.getMessage());
        }
        Lookup withoutData = lookup.defineHiddenClass(body, false);
        System.out.println("absent:" + (MethodHandles.classData(lookup, "_", Object.class) == null)
                + ":" + (MethodHandles.classDataAt(withoutData, "_", null, 99) == null)
                + ":" + initializations);

        byte[] constants = read("/hidden-data-constants.bin");
        Class<?> dynamic = lookup.defineHiddenClassWithClassData(constants, values, true).lookupClass();
        var whole = dynamic.getMethod("whole");
        var number = dynamic.getMethod("number");
        var word = dynamic.getMethod("word");
        System.out.println("constants:" + (whole.invoke(null) == values)
                + ":" + number.invoke(null) + ":" + (word.invoke(null) == text));
        values.set(0, Byte.valueOf((byte) 7));
        System.out.println("cached constant:" + number.invoke(null)
                + ":" + MethodHandles.classDataAt(defined, "_", long.class, 0));
    }
}
